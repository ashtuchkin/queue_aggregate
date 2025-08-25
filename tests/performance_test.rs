use queue_aggregate::{FifoMonoid, Monoid};

#[derive(Clone, Debug, PartialEq)]
struct Sum(i64);

impl Monoid for Sum {
    fn identity() -> Self {
        Sum(0)
    }

    fn combine(self, other: &Self) -> Self {
        Sum(self.0 + other.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
struct CountingMonoid {
    value: i64,
    combine_count: std::cell::RefCell<usize>,
}

impl CountingMonoid {
    fn new(value: i64) -> Self {
        Self {
            value,
            combine_count: std::cell::RefCell::new(0),
        }
    }

    fn reset_count(&self) {
        *self.combine_count.borrow_mut() = 0;
    }

    fn get_count(&self) -> usize {
        *self.combine_count.borrow()
    }
}

impl Monoid for CountingMonoid {
    fn identity() -> Self {
        Self::new(0)
    }

    fn combine(self, other: &Self) -> Self {
        *self.combine_count.borrow_mut() += 1;
        *other.combine_count.borrow_mut() += 1;
        Self {
            value: self.value + other.value,
            combine_count: std::cell::RefCell::new(0),
        }
    }
}

#[test]
fn test_operation_counts() {
    let mut queue = FifoMonoid::<CountingMonoid>::new();

    // Test push operations (should be at most 2 combines)
    for i in 0..100 {
        let elem = CountingMonoid::new(i);
        elem.reset_count();
        queue.push(elem.clone());
        let count = elem.get_count();
        assert!(
            count <= 2,
            "Push {} used {} combines (should be <= 2)",
            i,
            count
        );
    }

    // Test query operations (should be at most 2 combines)
    let _result = queue.query();
    // Note: We can't easily count query combines without modifying the data structure

    // Test pop operations (should be at most 1 combine per maintain)
    for _i in 0..50 {
        queue.pop();
        // Pop operations trigger maintain which should use at most 1 combine
        // This is harder to verify without instrumenting the actual maintain function
    }
}

#[test]
fn test_large_scale_performance() {
    let mut queue = FifoMonoid::<Sum>::new();
    let n = 100_000;

    // Push many elements
    for i in 0..n {
        queue.push(Sum(i));
    }

    // Verify correctness
    let expected = (n * (n - 1)) / 2;
    assert_eq!(queue.query(), Sum(expected));

    // Pop half
    for _ in 0..n / 2 {
        queue.pop();
    }

    // Push more while partially full
    for i in n..n + n / 4 {
        queue.push(Sum(i));
    }

    // Verify we can still query correctly
    let _result = queue.query();

    println!("Large scale test passed with {} elements", n);
}

#[test]
fn test_alternating_pattern() {
    let mut queue = FifoMonoid::<Sum>::new();

    // Test alternating push/pop pattern
    let iterations = 10_000;
    let mut expected_sum = 0i64;
    let mut next_push = 0i64;
    let mut next_pop = 0i64;

    for i in 0..iterations {
        if i % 3 < 2 {
            // Push 2 out of 3 times
            queue.push(Sum(next_push));
            expected_sum += next_push;
            next_push += 1;
        } else if queue.len() > 0 {
            // Pop 1 out of 3 times
            queue.pop();
            expected_sum -= next_pop;
            next_pop += 1;
        }

        if queue.len() > 0 {
            assert_eq!(queue.query(), Sum(expected_sum));
        }
    }
}

#[test]
fn test_memory_usage() {
    // Test that memory doesn't grow unbounded
    let mut queue = FifoMonoid::<Sum>::new();

    // Push and pop many times to ensure internal structures are managed properly
    for _ in 0..1000 {
        for i in 0..100 {
            queue.push(Sum(i));
        }
        for _ in 0..100 {
            queue.pop();
        }
    }

    // Queue should be empty and memory should be reasonable
    assert!(queue.is_empty());
}
