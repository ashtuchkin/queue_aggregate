use fifo_monoid::{FifoMonoid, Monoid};
use quickcheck::{quickcheck, Arbitrary, Gen, TestResult};
use std::collections::VecDeque;

#[derive(Clone, Debug, PartialEq)]
struct Sum(i64);

impl Monoid for Sum {
    fn identity() -> Self {
        Sum(0)
    }

    fn combine(&self, other: &Self) -> Self {
        Sum(self.0.saturating_add(other.0))
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Max(i64);

impl Monoid for Max {
    fn identity() -> Self {
        Max(i64::MIN)
    }

    fn combine(&self, other: &Self) -> Self {
        Max(self.0.max(other.0))
    }
}

// Operation type for property testing
#[derive(Clone, Debug)]
enum Operation {
    Push(i64),
    Pop,
    Query,
}

impl Arbitrary for Operation {
    fn arbitrary(g: &mut Gen) -> Self {
        let choice: u8 = u8::arbitrary(g) % 3;
        match choice {
            0 => Operation::Push(i64::arbitrary(g) % 1000), // Limit range to avoid overflow
            1 => Operation::Pop,
            _ => Operation::Query,
        }
    }
}

// Naive implementation for comparison
struct NaiveFifo<M: Monoid> {
    items: VecDeque<M>,
}

impl<M: Monoid> NaiveFifo<M> {
    fn new() -> Self {
        Self {
            items: VecDeque::new(),
        }
    }

    fn push(&mut self, value: M) {
        self.items.push_back(value);
    }

    fn pop(&mut self) -> Option<M> {
        self.items.pop_front()
    }

    fn query(&self) -> M {
        self.items
            .iter()
            .fold(M::identity(), |acc, x| acc.combine(x))
    }

    fn len(&self) -> usize {
        self.items.len()
    }
}

// Property: Our implementation should match naive implementation
fn prop_matches_naive_impl(operations: Vec<Operation>) -> TestResult {
    let mut fifo = FifoMonoid::<Sum>::new();
    let mut naive = NaiveFifo::<Sum>::new();

    for op in operations {
        match op {
            Operation::Push(val) => {
                fifo.push(Sum(val));
                naive.push(Sum(val));
            }
            Operation::Pop => {
                let fifo_result = fifo.pop();
                let naive_result = naive.pop();
                if fifo_result != naive_result {
                    return TestResult::failed();
                }
            }
            Operation::Query => {
                if fifo.query() != naive.query() {
                    return TestResult::failed();
                }
            }
        }

        // Also check length invariant
        if fifo.len() != naive.len() {
            return TestResult::failed();
        }
    }

    TestResult::passed()
}

// Property: Push then pop should return the same value
fn prop_push_pop_identity(values: Vec<i64>) -> TestResult {
    if values.is_empty() {
        return TestResult::discard();
    }

    let mut fifo = FifoMonoid::<Sum>::new();

    // Push all values
    for &val in &values {
        fifo.push(Sum(val));
    }

    // Pop all values and check they match
    for &val in &values {
        match fifo.pop() {
            Some(Sum(popped)) => {
                if popped != val {
                    return TestResult::failed();
                }
            }
            None => return TestResult::failed(),
        }
    }

    // Queue should be empty
    if !fifo.is_empty() {
        return TestResult::failed();
    }

    TestResult::passed()
}

// Property: Query on empty queue returns identity
fn prop_empty_query_is_identity() -> bool {
    let fifo = FifoMonoid::<Sum>::new();
    fifo.query() == Sum::identity()
}

// Property: Single element query equals the element
fn prop_single_element_query(value: i64) -> bool {
    let mut fifo = FifoMonoid::<Sum>::new();
    fifo.push(Sum(value));
    fifo.query() == Sum(value)
}

// Property: Order matters for non-commutative monoids
#[derive(Clone, Debug, PartialEq)]
struct StringConcat(String);

impl Monoid for StringConcat {
    fn identity() -> Self {
        StringConcat(String::new())
    }

    fn combine(&self, other: &Self) -> Self {
        StringConcat(format!("{}{}", self.0, other.0))
    }
}

fn prop_maintains_order() -> bool {
    let mut fifo = FifoMonoid::<StringConcat>::new();

    fifo.push(StringConcat("a".to_string()));
    fifo.push(StringConcat("b".to_string()));
    fifo.push(StringConcat("c".to_string()));

    let result = fifo.query();
    result == StringConcat("abc".to_string())
}

// Property: Max monoid correctness
fn prop_max_monoid(values: Vec<i64>) -> TestResult {
    if values.is_empty() {
        return TestResult::discard();
    }

    let mut fifo = FifoMonoid::<Max>::new();
    let mut current_values = Vec::new();

    for &val in &values {
        fifo.push(Max(val));
        current_values.push(val);

        let expected_max = *current_values.iter().max().unwrap();
        if fifo.query() != Max(expected_max) {
            return TestResult::failed();
        }
    }

    TestResult::passed()
}

// Property: Alternating push/pop maintains invariants
fn prop_alternating_operations(push_values: Vec<i32>, pop_ratio: u8) -> TestResult {
    if push_values.is_empty() {
        return TestResult::discard();
    }

    let mut fifo = FifoMonoid::<Sum>::new();
    let mut expected_sum = 0i64;
    let mut pushed_values = VecDeque::new();

    for (i, &val) in push_values.iter().enumerate() {
        // Always push
        let val64 = val as i64;
        fifo.push(Sum(val64));
        pushed_values.push_back(val64);
        expected_sum = expected_sum.saturating_add(val64);

        if fifo.query() != Sum(expected_sum) {
            return TestResult::failed();
        }

        // Sometimes pop (based on index and pop_ratio)
        if i % 3 == (pop_ratio % 3) as usize && !pushed_values.is_empty() {
            if let Some(pop_val) = pushed_values.pop_front() {
                fifo.pop();
                expected_sum = expected_sum.saturating_sub(pop_val);

                if !fifo.is_empty() && fifo.query() != Sum(expected_sum) {
                    return TestResult::failed();
                }
            }
        }
    }

    TestResult::passed()
}

#[test]
fn test_property_matches_naive() {
    quickcheck(prop_matches_naive_impl as fn(Vec<Operation>) -> TestResult);
}

#[test]
fn test_property_push_pop_identity() {
    quickcheck(prop_push_pop_identity as fn(Vec<i64>) -> TestResult);
}

#[test]
fn test_property_empty_query() {
    quickcheck(prop_empty_query_is_identity as fn() -> bool);
}

#[test]
fn test_property_single_element() {
    quickcheck(prop_single_element_query as fn(i64) -> bool);
}

#[test]
fn test_property_order_maintained() {
    assert!(prop_maintains_order());
}

#[test]
fn test_property_max_monoid() {
    quickcheck(prop_max_monoid as fn(Vec<i64>) -> TestResult);
}

#[test]
fn test_property_alternating() {
    quickcheck(prop_alternating_operations as fn(Vec<i32>, u8) -> TestResult);
}
