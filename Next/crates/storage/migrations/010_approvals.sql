-- Simulation receipts only. Live credentials and pending permissions never go on disk.
CREATE TABLE approvals (
    run TEXT PRIMARY KEY REFERENCES runs(id),
    receipt BLOB NOT NULL
) STRICT;
CREATE TABLE charges (
    run TEXT NOT NULL REFERENCES approvals(run),
    number INTEGER NOT NULL,
    ceiling INTEGER NOT NULL CHECK(ceiling>0),
    spent INTEGER CHECK(spent BETWEEN 0 AND ceiling),
    poll_after INTEGER NOT NULL DEFAULT 0 CHECK(poll_after>=0),
    cancellation INTEGER NOT NULL DEFAULT 0 CHECK(cancellation IN (0,1)),
    PRIMARY KEY(run,number),
    FOREIGN KEY(run,number) REFERENCES slots(run,number)
) STRICT, WITHOUT ROWID;
CREATE TRIGGER fixed_receipt BEFORE UPDATE ON approvals BEGIN
 SELECT RAISE(ABORT,'immutable quote');
END;
CREATE TRIGGER final_charge BEFORE UPDATE ON charges
WHEN NEW.ceiling<>OLD.ceiling OR (OLD.spent IS NOT NULL AND NEW.spent IS NOT OLD.spent)
BEGIN SELECT RAISE(ABORT,'immutable settlement'); END;
PRAGMA user_version=10;
