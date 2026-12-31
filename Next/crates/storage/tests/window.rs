use imagegrid_storage::project::*;
use rusqlite::Connection;
#[test]
fn hundred_thousand_items_have_a_bounded_wire_window() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("p");
    let mut p = Project::create(&path, "large", "Large").unwrap();
    Connection::open(path.join(DATABASE))
        .unwrap()
        .execute_batch(
            "
        BEGIN;
        INSERT INTO sources VALUES('s',NULL);
        WITH RECURSIVE n(i) AS (VALUES(0) UNION ALL SELECT i+1 FROM n WHERE i<99999)
          INSERT INTO items SELECT printf('card-%06d',i),'s',NULL,NULL FROM n;
        INSERT INTO item_details SELECT id,'title',NULL FROM items;
        INSERT INTO sequence_items SELECT 'main',id,CAST(substr(id,6) AS INTEGER) FROM items;
        COMMIT;",
        )
        .unwrap();
    p.create_selection(0, "test", "Test").unwrap();
    for offset in [0, 50000, 99960] {
        let w = p.window(None, offset).unwrap();
        assert_eq!(w.count, 100000);
        assert!(w.cards.len() <= 60);
        assert_eq!(w.cards[0].id, format!("card-{offset:06}"));
        let size = serde_json::to_vec(&w).unwrap().len();
        assert!(size < 12000, "{size}");
    }

    p.focus(1, "test", Some("card-099991")).unwrap();
    let mut index = Default::default();
    let w = p.board(&mut index, None).unwrap();
    assert_eq!(w.cards.len(), 20);
    assert_eq!(
        w.board.unwrap().source,
        [Some("card-099990".into()), Some("card-099992".into())]
    );
    let db = Connection::open(path.join(DATABASE)).unwrap();
    db.execute_batch("UPDATE placements SET ribbon_id='final' WHERE item_id IN ('card-000002','card-099991','card-099999');
        UPDATE project SET revision=revision+1;").unwrap();
    let w = p.board(&mut index, None).unwrap();
    assert!(w.cards.len() <= 60);
    assert_eq!(
        w.board.unwrap().lanes[2].ids,
        ["card-000002", "card-099991", "card-099999"]
    );
    drop(p);
    let restored = Project::open(&path, Access::ReadOnly)
        .unwrap()
        .focused_window(None)
        .unwrap();
    assert_eq!(restored.offset, 99960);
    assert_eq!(restored.focus.as_deref(), Some("card-099991"));
    assert_eq!(restored.cards[31].id, "card-099991");
}
