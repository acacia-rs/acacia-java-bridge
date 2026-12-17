//! acacia's packet ids for every protocol against the 26.3 jar's registration order (`tools/jar-oracle/Ids.java`).

use std::collections::HashMap;

use acacia_java_proto::ids::{configuration, handshake, login, play, status};

type Name = fn(i32) -> Option<&'static str>;

#[test]
fn every_id_of_every_state_is_the_jars() {
    let tables: [(&str, &str, Name); 9] = [
        ("handshake", "serverbound", handshake::serverbound::name),
        ("status", "clientbound", status::clientbound::name),
        ("status", "serverbound", status::serverbound::name),
        ("login", "clientbound", login::clientbound::name),
        ("login", "serverbound", login::serverbound::name),
        ("configuration", "clientbound", configuration::clientbound::name),
        ("configuration", "serverbound", configuration::serverbound::name),
        ("play", "clientbound", play::clientbound::name),
        ("play", "serverbound", play::serverbound::name),
    ];
    let mut jar: HashMap<(&str, &str), Vec<&str>> = HashMap::new();
    for line in include_str!("jar_values/ids.txt").lines() {
        let [state, direction, id, name] = line.split(' ').collect::<Vec<_>>()[..] else { panic!("{line}") };
        let names = jar.entry((state, direction)).or_default();
        assert_eq!(names.len(), id.parse::<usize>().unwrap(), "{line}");
        names.push(name);
    }
    assert_eq!(jar.len(), tables.len());
    for (state, direction, name) in tables {
        let ours: Vec<_> = (0..).map_while(|id| name(id)).collect();
        // the jar's four `debug/*` names are `debug_*` in acacia's generated idents
        let theirs: Vec<_> = jar[&(state, direction)].iter().map(|n| n.replace('/', "_")).collect();
        assert_eq!(ours, theirs, "{state} {direction}");
    }
}
