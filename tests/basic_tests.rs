use std::{collections::VecDeque, fmt::Display};

use queue_aggregate::{FifoMonoid, Monoid};
use quickcheck::{Arbitrary, Gen, QuickCheck, TestResult};

#[derive(Clone, Debug, PartialEq)]
struct StringConcat(pub String);

impl Monoid for StringConcat {
    fn identity() -> Self {
        StringConcat("".to_string())
    }

    fn combine(self, other: &Self) -> Self {
        StringConcat(format!("{}{}", self.0, other.0))
    }
}

impl Display for StringConcat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for StringConcat {
    fn from(value: &str) -> Self {
        StringConcat(value.to_string())
    }
}

#[test]
fn basic_tests() {
    let mut q = FifoMonoid::<StringConcat>::new();

    assert_eq!(q.query(), StringConcat::identity());

    q.push("a".into());
    assert_eq!(q.query().to_string(), "a");
    assert_eq!(q.pop().unwrap().to_string(), "a");

    q.push("b".into());
    q.push("c".into());
    assert_eq!(q.query().to_string(), "bc");

    assert_eq!(q.pop().unwrap().to_string(), "b");
    assert_eq!(q.query().to_string(), "c");

    q.push("d".into());
    q.push("e".into());

    assert_eq!(q.query().to_string(), "cde");

    assert_eq!(q.pop().unwrap().to_string(), "c");
    assert_eq!(q.pop().unwrap().to_string(), "d");
    assert_eq!(q.pop().unwrap().to_string(), "e");
    assert_eq!(q.pop(), None);

    assert_eq!(q.query().to_string(), "");
}

// Operation type for property testing
#[derive(Clone, Debug)]
enum Operation {
    Push,
    Pop,
}

impl Arbitrary for Operation {
    fn arbitrary(g: &mut Gen) -> Self {
        // Bias to more Push (keeps queue non-empty, exercises pop paths too)
        match u8::arbitrary(g) % 3 {
            0 => Operation::Pop,
            _ => Operation::Push,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct ListMonoid(pub Vec<usize>);

impl Monoid for ListMonoid {
    fn identity() -> Self {
        Self(Default::default())
    }

    fn combine(mut self, other: &Self) -> Self {
        self.0.extend_from_slice(&other.0);
        self
    }
}

/// Queue with a List monoid is equivalent to a regular VecDeque.
fn prop_matches_list_impl(operations: Vec<Operation>) -> TestResult {
    let mut fifo = FifoMonoid::new();
    let mut oracle = VecDeque::new();

    let mut push_idx = 0;
    for op in operations {
        match op {
            Operation::Push => {
                fifo.push(ListMonoid(vec![push_idx]));
                oracle.push_back(push_idx);
                push_idx += 1;
            }
            Operation::Pop => {
                let pop_res = fifo.pop().map(|l| l.0);
                let expected_res = oracle.pop_front().map(|v| vec![v]);
                if pop_res != expected_res {
                    return TestResult::failed();
                }
            }
        }
        fifo.check();

        let query_res = fifo.query().0;
        let expected_res = oracle.iter().copied().collect::<Vec<_>>();

        if query_res != expected_res {
            return TestResult::failed();
        }
    }

    TestResult::passed()
}

#[test]
fn test_property_matches_list() {
    QuickCheck::new()
        .tests(10_000)
        .max_tests(20_000)
        .quickcheck(prop_matches_list_impl as fn(Vec<Operation>) -> TestResult);
}
