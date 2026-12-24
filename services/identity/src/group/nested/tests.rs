use super::*;
use std::{hint::black_box, time::Instant};

fn id(n: usize) -> Id {
    Id::from_bytes((n as u128).to_be_bytes())
}

type Graph = BTreeMap<Id, Roster>;

fn chain(len: usize) -> Graph {
    (0..len)
        .map(|n| {
            let mut r = Roster::default();
            if n + 1 < len {
                r.nested.insert(id(n + 1));
            }
            (id(n), r)
        })
        .collect()
}

#[test]
fn cycle_budget_and_independent_seats() -> Result<()> {
    let lee = id(100);
    let mut graph = chain(MAX_GROUPS + 1);
    let check = |g: &Graph, visits: &mut usize| {
        eligible(
            id(0),
            lee,
            |key| {
                *visits += 1;
                Ok(&g[&key])
            },
            |_, _| Ok(true),
        )
    };
    let child = graph.get_mut(&id(MAX_GROUPS - 1)).unwrap();
    child.nested.insert(id(0));
    graph.get_mut(&id(MAX_GROUPS)).unwrap().members.insert(lee);
    let mut visits = 0;
    assert!(!check(&graph, &mut visits)?);
    assert_eq!(visits, MAX_GROUPS);
    graph
        .get_mut(&id(MAX_GROUPS - 1))
        .unwrap()
        .members
        .insert(lee);
    graph.get_mut(&id(0)).unwrap().members.insert(lee);
    visits = 0;
    assert!(check(&graph, &mut visits)?);
    assert_eq!(visits, 1);
    graph.get_mut(&id(0)).unwrap().members.remove(&lee);
    assert!(check(&graph, &mut 0)?);
    let end = graph.get_mut(&id(MAX_GROUPS - 1)).unwrap();
    end.members.clear();
    end.visits.insert(
        id(101),
        Visit {
            member: lee,
            serial: 1,
            through: Some(1),
        },
    );
    assert!(!check(&graph, &mut 0)?);
    Ok(())
}

// Experiment only. A synchronous index for a fixed local graph with 16
// groups, no deadlines and a known set of possible readers. Membership
// updates recompute the affected row only. Never use these rows as evidence.
struct Row {
    member: Id,
    direct: u16,
    reachable: u16,
}

struct Index {
    groups: [Id; MAX_GROUPS],
    parents: [u16; MAX_GROUPS],
    rows: Box<[Row]>,
}

impl Index {
    fn new(graph: &Graph, readers: &[Id]) -> Self {
        let groups: [Id; MAX_GROUPS] = std::array::from_fn(id);
        let mut parents = [0; MAX_GROUPS];
        for (n, group) in groups.iter().enumerate() {
            for child in &graph[group].nested {
                parents[groups.binary_search(child).unwrap()] |= 1 << n;
            }
        }
        let rows = readers
            .iter()
            .map(|&member| Row {
                member,
                direct: 0,
                reachable: 0,
            })
            .collect();
        Self {
            groups,
            parents,
            rows,
        }
    }

    fn apply(&mut self, group: Id, member: Id, add: bool) {
        let bit = 1 << self.groups.binary_search(&group).unwrap();
        let n = self
            .rows
            .binary_search_by_key(&member, |r| r.member)
            .unwrap();
        let row = &mut self.rows[n];
        if add {
            row.direct |= bit
        } else {
            row.direct &= !bit
        }
        let mut todo = row.direct;
        row.reachable = 0;
        while todo != 0 {
            let group = todo.trailing_zeros() as usize;
            row.reachable |= 1 << group;
            todo = (todo | self.parents[group]) & !row.reachable;
        }
    }

    fn contains(&self, group: Id, member: Id) -> bool {
        let n = self.groups.binary_search(&group).unwrap();
        self.rows
            .binary_search_by_key(&member, |r| r.member)
            .is_ok_and(|r| self.rows[r].reachable & (1 << n) != 0)
    }
}

#[derive(Default)]
struct Timing {
    lookup_ns: u128,
    update_ns: u128,
    withdrawal_ns: u128,
}

fn measure(indexed: bool) -> Result<Timing> {
    let mut g = chain(MAX_GROUPS);
    let end = id(MAX_GROUPS - 1);
    g.get_mut(&end).unwrap().nested.insert(id(0));
    let readers: Vec<_> = (100..200).map(id).collect();
    let mut index = indexed.then(|| Index::new(&g, &readers));
    let update = |g: &mut Graph, i: &mut Option<Index>, member, add| {
        let members = &mut g.get_mut(&end).unwrap().members;
        if add {
            assert!(members.insert(member));
        } else {
            assert!(members.remove(&member));
        }
        if let Some(i) = i {
            i.apply(end, member, add);
        }
    };
    let check = |g: &Graph, i: &Option<Index>, member| {
        if let Some(i) = i {
            Ok(i.contains(id(0), member))
        } else {
            eligible(
                id(0),
                member,
                |k| Ok(&g[&k]),
                |k, n| Ok(g[&k].changes.len() == n),
            )
        }
    };
    for &reader in &readers {
        update(&mut g, &mut index, reader, true);
    }
    let mut costs = Timing::default();
    for _ in 0..10 {
        let start = Instant::now();
        for &reader in &readers {
            assert!(black_box(check(&g, &index, black_box(reader))?));
        }
        costs.lookup_ns += start.elapsed().as_nanos();
    }
    for reader in readers {
        let start = Instant::now();
        update(&mut g, &mut index, reader, false);
        costs.update_ns += start.elapsed().as_nanos();
        assert!(!check(&g, &index, reader)?);
        costs.withdrawal_ns += start.elapsed().as_nanos();
        let start = Instant::now();
        update(&mut g, &mut index, reader, true);
        costs.update_ns += start.elapsed().as_nanos();
    }
    Ok(costs)
}

#[test]
fn compare_nested_reader_costs() -> Result<()> {
    let queue_bytes = size_of::<Vec<Step>>() + MAX_GROUPS * size_of::<Step>();
    let index_bytes = size_of::<Index>() + 100 * size_of::<Row>();
    println!("walk_bytes={queue_bytes} index_bytes={index_bytes}");
    for indexed in [false, true] {
        let mut runs: Vec<_> = (0..5).map(|_| measure(indexed)).collect::<Result<_>>()?;
        let mut median = |key: fn(&Timing) -> u128| {
            runs.sort_by_key(key);
            key(&runs[2])
        };
        println!(
            "indexed={indexed} lookup_ns={} update_ns={} withdrawal_ns={}",
            median(|t| t.lookup_ns) / 1000,
            median(|t| t.update_ns) / 200,
            median(|t| t.withdrawal_ns) / 100
        );
    }
    Ok(())
}
