//! A breadth-first explicit-state model checker with shortest counterexample traces.

use std::collections::{HashMap, VecDeque};
use std::fmt::Debug;
use std::hash::Hash;

pub trait Model {
    type State: Clone + Eq + Hash + Debug;
    fn init(&self) -> Vec<Self::State>;
    /// Every enabled step from `s`, with a label for traces.
    fn next(&self, s: &Self::State) -> Vec<(&'static str, Self::State)>;
    /// Names of the invariants broken in `s` (empty when all hold).
    fn check(&self, s: &Self::State) -> Vec<&'static str>;
}

/// A counter-example: the broken invariants and the steps (label, state) that lead there.
pub type Violation<S> = (Vec<&'static str>, Vec<(&'static str, S)>);

#[derive(Debug)]
pub struct Report<S> {
    pub states: usize,
    pub max_depth: usize,
    /// The first violation found (shortest trace), if any.
    pub violation: Option<Violation<S>>,
}

pub fn run<M: Model>(m: &M) -> Report<M::State> {
    let mut parent: HashMap<M::State, Option<(M::State, &'static str)>> = HashMap::new();
    let mut depth: HashMap<M::State, usize> = HashMap::new();
    let mut queue = VecDeque::new();
    for s in m.init() {
        parent.insert(s.clone(), None);
        depth.insert(s.clone(), 0);
        queue.push_back(s);
    }
    let mut max_depth = 0;
    while let Some(s) = queue.pop_front() {
        let broken = m.check(&s);
        if !broken.is_empty() {
            // Rebuild the shortest trace from the initial state.
            let mut trace = vec![("(violation)", s.clone())];
            let mut cur = s.clone();
            while let Some(Some((p, label))) = parent.get(&cur) {
                trace.last_mut().expect("trace has a step").0 = label;
                trace.push(("", p.clone()));
                cur = p.clone();
            }
            trace.last_mut().expect("trace has an initial state").0 = "(initial)";
            trace.reverse();
            return Report { states: parent.len(), max_depth, violation: Some((broken, trace)) };
        }
        let d = depth[&s];
        max_depth = max_depth.max(d);
        for (label, n) in m.next(&s) {
            if !parent.contains_key(&n) {
                parent.insert(n.clone(), Some((s.clone(), label)));
                depth.insert(n.clone(), d + 1);
                queue.push_back(n);
            }
        }
    }
    Report { states: parent.len(), max_depth, violation: None }
}

/// A readable trace: one line per step.
pub fn show<S: Debug>(trace: &[(&'static str, S)]) -> String {
    trace.iter().enumerate().map(|(i, (label, s))| format!("{i:>2}. {label:<34} {s:?}")).collect::<Vec<_>>().join("\n")
}
