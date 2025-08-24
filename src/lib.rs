//! A FIFO queue augmented with monoid operations for efficient windowed aggregates.
//!
//! This library provides constant-time push, pop, and query operations while
//! maintaining an aggregate value over all elements in the queue.

use std::collections::BTreeMap;

/// Example monoids
pub mod monoids;

/// A trait for types that form a monoid under some associative binary operation.
///
/// A monoid consists of:
/// - An associative binary operation (`combine`)
/// - An identity element (`identity`)
///
/// Laws that implementations must satisfy:
/// - **Identity**: `a.combine(identity()) == a` and `identity().combine(a) == a`
/// - **Associativity**: `a.combine(b.combine(c)) == (a.combine(b)).combine(c)`
pub trait Monoid: Clone {
    /// Returns the identity element for this monoid.
    ///
    /// The identity element `e` satisfies: `a.combine(e) == a` for all `a`.
    fn identity() -> Self;

    /// Combines two elements using the monoid's binary operation.
    ///
    /// This operation must be associative: `a.combine(b.combine(c)) == (a.combine(b)).combine(c)`
    fn combine(&self, other: &Self) -> Self;
}

/// A FIFO queue augmented with monoid operations.
///
/// This data structure maintains a queue of monoid elements and allows
/// querying the aggregate (product) of all elements in constant time.
///
/// # Performance
///
/// All operations run in worst-case O(1) time:
/// - `push`: At most 2 monoid multiplications
/// - `pop`: At most 1 monoid multiplication
/// - `query`: At most 2 monoid multiplications
#[derive(Clone, Debug)]
pub struct FifoMonoid<M: Monoid> {
    /// Store containing either raw values or suffix products
    store: BTreeMap<usize, M>,
    /// Store containing original input values (for returning on pop)
    input_values: BTreeMap<usize, M>,

    /// Index where pop occurs
    pop_idx: usize,
    /// Index where push occurs
    push_idx: usize,

    /// Write cursor for suffix product computation (moves backwards)
    write_cursor: usize,

    /// Start of staging list
    first_staging_idx: usize,
    /// Product of all elements in staging list
    staging_product: M,

    /// Start of ingestion list
    first_ingestion_idx: usize,
    /// Running product of all elements in ingestion list
    ingestion_product: M,
}

impl<M: Monoid> FifoMonoid<M> {
    /// Creates a new empty FIFO monoid queue.
    pub fn new() -> Self {
        Self {
            store: BTreeMap::new(),
            input_values: BTreeMap::new(),
            pop_idx: 0,
            push_idx: 0,
            write_cursor: 0,
            first_staging_idx: 0,
            staging_product: M::identity(),
            first_ingestion_idx: 0,
            ingestion_product: M::identity(),
        }
    }

    /// Pushes a new element onto the back of the queue.
    ///
    /// # Time Complexity
    /// O(1) worst-case with at most 2 monoid multiplications.
    pub fn push(&mut self, value: M) {
        self.store.insert(self.push_idx, value.clone());
        self.input_values.insert(self.push_idx, value.clone());
        self.push_idx += 1;
        self.ingestion_product = self.ingestion_product.combine(&value);
        self.maintain(false);
    }

    /// Removes and returns the element at the front of the queue.
    ///
    /// Returns `None` if the queue is empty.
    ///
    /// # Time Complexity
    /// O(1) worst-case with at most 1 monoid multiplication.
    pub fn pop(&mut self) -> Option<M> {
        if self.pop_idx == self.push_idx {
            return None;
        }

        let value = self.input_values.remove(&self.pop_idx)?;
        self.store.remove(&self.pop_idx);
        self.pop_idx += 1;
        self.maintain(true);
        Some(value)
    }

    /// Returns the aggregate (monoid product) of all elements in the queue.
    ///
    /// Returns the identity element if the queue is empty.
    ///
    /// # Time Complexity
    /// O(1) worst-case with at most 2 monoid multiplications.
    pub fn query(&self) -> M {
        if self.pop_idx == self.push_idx {
            return M::identity();
        }

        let mut ret = self.store[&self.pop_idx].clone();

        if self.pop_idx < self.write_cursor {
            ret = ret.combine(&self.staging_product);
        }

        ret = ret.combine(&self.ingestion_product);
        ret
    }

    /// Returns the number of elements in the queue.
    pub fn len(&self) -> usize {
        self.push_idx - self.pop_idx
    }

    /// Returns `true` if the queue is empty.
    pub fn is_empty(&self) -> bool {
        self.pop_idx == self.push_idx
    }

    /// Returns a reference to the front element without removing it.
    ///
    /// Returns `None` if the queue is empty.
    pub fn peek_front(&self) -> Option<&M> {
        self.input_values.get(&self.pop_idx)
    }

    /// Returns a reference to the back element.
    ///
    /// Returns `None` if the queue is empty.
    pub fn peek_back(&self) -> Option<&M> {
        if self.push_idx > self.pop_idx {
            self.input_values.get(&(self.push_idx - 1))
        } else {
            None
        }
    }

    /// Clears the queue, removing all elements.
    pub fn clear(&mut self) {
        self.store.clear();
        self.input_values.clear();
        self.pop_idx = 0;
        self.push_idx = 0;
        self.write_cursor = 0;
        self.first_staging_idx = 0;
        self.staging_product = M::identity();
        self.first_ingestion_idx = 0;
        self.ingestion_product = M::identity();
    }

    /// Performs incremental maintenance to balance the three sections.
    fn maintain(&mut self, for_pop: bool) {
        if self.write_cursor > self.pop_idx {
            self.advance(for_pop);
        }
        if self.write_cursor <= self.pop_idx {
            self.promote();
        }
    }

    /// Advances the write cursor, computing suffix products.
    fn advance(&mut self, for_pop: bool) {
        // Check if we need to advance based on constraints
        if !for_pop
            && self.push_idx - self.first_ingestion_idx
                <= self.first_ingestion_idx - self.write_cursor
        {
            // ingestion <= updated suffix list, we can stop
            return;
        }
        if for_pop {
            // Calculate work left in staging carefully to avoid underflow
            let work_left = if self.write_cursor >= self.first_staging_idx {
                self.write_cursor - self.first_staging_idx
            } else {
                0 // No work left in staging if write_cursor is already past it
            };
            if work_left <= self.first_staging_idx - self.pop_idx {
                // work left in staging <= old excretion, we can stop
                return;
            }
        }

        self.write_cursor -= 1;
        let curr = self.store[&self.write_cursor].clone();

        let update = if self.write_cursor < self.first_staging_idx {
            // Outside the staging list, update with staging product
            curr.combine(&self.staging_product)
        } else {
            // In the staging list, compute regular suffix product
            curr.combine(&self.store[&(self.write_cursor + 1)])
        };

        self.store.insert(self.write_cursor, update);
    }

    /// Promotes ingestion list to staging list.
    fn promote(&mut self) {
        self.staging_product = self.ingestion_product.clone();
        self.ingestion_product = M::identity();
        self.first_staging_idx = self.first_ingestion_idx;

        if self.pop_idx == self.push_idx {
            // Empty FIFO
            self.write_cursor = self.push_idx;
            self.ingestion_product = M::identity();
        } else {
            self.write_cursor = self.push_idx - 1;
            self.first_ingestion_idx = self.push_idx;
        }
    }
}

impl<M: Monoid> Default for FifoMonoid<M> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    struct Sum(i32);

    impl Monoid for Sum {
        fn identity() -> Self {
            Sum(0)
        }

        fn combine(&self, other: &Self) -> Self {
            Sum(self.0 + other.0)
        }
    }

    #[derive(Clone, Debug, PartialEq)]
    struct Max(i32);

    impl Monoid for Max {
        fn identity() -> Self {
            Max(i32::MIN)
        }

        fn combine(&self, other: &Self) -> Self {
            Max(self.0.max(other.0))
        }
    }

    #[test]
    fn test_sum_monoid() {
        let mut queue = FifoMonoid::new();

        assert_eq!(queue.query(), Sum(0));
        assert_eq!(queue.len(), 0);
        assert!(queue.is_empty());

        queue.push(Sum(5));
        queue.push(Sum(3));
        queue.push(Sum(7));

        assert_eq!(queue.query(), Sum(15));
        assert_eq!(queue.len(), 3);
        assert!(!queue.is_empty());

        assert_eq!(queue.pop(), Some(Sum(5)));
        assert_eq!(queue.query(), Sum(10));
        assert_eq!(queue.len(), 2);

        queue.push(Sum(2));
        assert_eq!(queue.query(), Sum(12));

        assert_eq!(queue.pop(), Some(Sum(3)));
        assert_eq!(queue.pop(), Some(Sum(7)));
        assert_eq!(queue.pop(), Some(Sum(2)));
        assert_eq!(queue.pop(), None);

        assert_eq!(queue.query(), Sum(0));
        assert!(queue.is_empty());
    }

    #[test]
    fn test_max_monoid() {
        let mut queue = FifoMonoid::new();

        queue.push(Max(3));
        queue.push(Max(7));
        queue.push(Max(2));
        queue.push(Max(9));
        queue.push(Max(1));

        assert_eq!(queue.query(), Max(9));

        queue.pop();
        assert_eq!(queue.query(), Max(9));

        queue.pop();
        queue.pop();
        assert_eq!(queue.query(), Max(9));

        queue.pop();
        assert_eq!(queue.query(), Max(1));
    }

    #[test]
    fn test_large_queue() {
        let mut queue = FifoMonoid::new();
        let n = 1000;

        for i in 0..n {
            queue.push(Sum(i));
        }

        let expected_sum = (n * (n - 1)) / 2;
        assert_eq!(queue.query(), Sum(expected_sum));

        for i in 0..n / 2 {
            assert_eq!(queue.pop(), Some(Sum(i)));
        }

        let remaining_sum = (n * (n - 1)) / 2 - ((n / 2) * (n / 2 - 1)) / 2;
        assert_eq!(queue.query(), Sum(remaining_sum));
    }

    #[test]
    fn test_peek() {
        let mut queue = FifoMonoid::new();

        assert_eq!(queue.peek_front(), None);
        assert_eq!(queue.peek_back(), None);

        queue.push(Sum(1));
        queue.push(Sum(2));
        queue.push(Sum(3));

        assert_eq!(queue.peek_front(), Some(&Sum(1)));
        assert_eq!(queue.peek_back(), Some(&Sum(3)));

        queue.pop();
        assert_eq!(queue.peek_front(), Some(&Sum(2)));
        assert_eq!(queue.peek_back(), Some(&Sum(3)));
    }

    #[test]
    fn test_clear() {
        let mut queue = FifoMonoid::new();

        for i in 0..10 {
            queue.push(Sum(i));
        }

        queue.clear();
        assert_eq!(queue.len(), 0);
        assert!(queue.is_empty());
        assert_eq!(queue.query(), Sum(0));
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn test_alternating_push_pop() {
        let mut queue = FifoMonoid::new();

        queue.push(Sum(1));
        queue.push(Sum(2));
        assert_eq!(queue.query(), Sum(3));

        assert_eq!(queue.pop(), Some(Sum(1)));
        assert_eq!(queue.query(), Sum(2));

        queue.push(Sum(3));
        assert_eq!(queue.query(), Sum(5));

        queue.push(Sum(4));
        assert_eq!(queue.query(), Sum(9));

        assert_eq!(queue.pop(), Some(Sum(2)));
        assert_eq!(queue.query(), Sum(7));

        assert_eq!(queue.pop(), Some(Sum(3)));
        assert_eq!(queue.pop(), Some(Sum(4)));
        assert!(queue.is_empty());
    }
}
