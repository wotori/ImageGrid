//! The only transitions for a costed simulation. No external work inside write transactions.
use crate::{
    billing::receipt,
    project::{Error, Project, advance},
    queue::{active, record},
    session::check_revision,
};
use imagegrid_providers::{
    External, JobId,
    simulation::{Terms, job},
};
use rusqlite::params;

impl Project {
    pub fn claim_simulation(
        &mut self,
        id: &str,
        number: u8,
        expected: u64,
        terms: &Terms,
        now: u64,
    ) -> Result<bool, Error> {
        let tx = self.write_tx()?;
        let run = active(&tx, id)?;
        let bill = receipt(&tx, &run)?;
        if !bill
            .offer
            .valid(terms, run.snapshot.request.params.count, now)
        {
            return Err(Error::InvalidInput("Quote expired or changed".into()));
        }
        let slot = run
            .slots
            .iter()
            .find(|s| s.number == number)
            .ok_or(Error::Missing)?;
        if slot.state != "confirmed" {
            return Ok(false);
        }
        check_revision(&tx, expected)?;
        let sql = "SELECT count(*) FROM slots s JOIN approvals a ON a.run=s.run
            JOIN runs r ON r.id=s.run WHERE historical=0
            AND state IN ('sending','accepted','running','unknown')";
        let busy: u32 = tx.query_row(sql, [], |row| row.get(0))?;
        if busy >= u32::from(terms.parallel) {
            return Ok(false);
        }
        if bill.charges[usize::from(number) - 1].spent.is_some() {
            return Err(Error::InvalidProject);
        }
        let sql = "UPDATE slots SET state='sending',attempt=1 WHERE run=? AND number=? AND state='confirmed' AND attempt=0";
        if tx.execute(sql, params![id, number])? != 1 {
            return Err(Error::InvalidProject);
        }
        record(&tx, id, number, "sending")?;
        advance(&tx)?;
        tx.commit()?;
        Ok(true)
    }
    pub fn acknowledge(
        &mut self,
        id: &str,
        n: u8,
        response: Option<External<JobId>>,
    ) -> Result<(), Error> {
        let tx = self.write_tx()?;
        let run = active(&tx, id)?;
        receipt(&tx, &run)?;
        let external = response.filter(|j| j == &job(id, n)).map(|j| j.id.0);
        let state = if external.is_some() {
            "accepted"
        } else {
            "unknown"
        };
        let sql = "UPDATE slots SET state=?,job=? WHERE run=? AND number=? AND state='sending' AND attempt=1";
        if tx.execute(sql, params![state, external, id, n])? != 1 {
            return Err(Error::CommandConflict);
        }
        record(&tx, id, n, state)?;
        advance(&tx)?;
        tx.commit()?;
        Ok(())
    }
}
