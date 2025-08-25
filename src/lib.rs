//! A FIFO queue augmented with monoid operations for efficient windowed aggregates.
//!
//! This library provides constant-time push, pop, and query operations while
//! maintaining an aggregate value over all elements in the queue.

use std::cmp::{max, min};
use std::collections::VecDeque;
use std::fmt::Debug;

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
    /// The identity element `e` satisfies: `a.combine(e) == e.combine(a) == a`.
    fn identity() -> Self;

    /// Combines two elements using the monoid's binary operation.
    ///
    /// This operation must be associative: `a.combine(b.combine(c)) == (a.combine(b)).combine(c)`
    fn combine(self, other: &Self) -> Self;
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
    store: VecDeque<M>,
    /// Store containing original input values (for returning on pop)
    input_values: VecDeque<M>,

    /// Write cursor for suffix product computation. Points at the item that
    /// was already processed.
    write_cursor: usize,

    /// Start of staging list, ends right before ingestion list
    first_staging_idx: usize,
    /// Product of all elements in staging list. None if identity.
    staging_product: Option<M>,

    /// Start of ingestion list, goes all the way until the end of the store.
    first_ingestion_idx: usize,
    /// Running product of all elements in ingestion list. None if identity.
    ingestion_product: Option<M>,
}

impl<M: Monoid> FifoMonoid<M> {
    /// Creates a new empty FIFO monoid queue.
    pub fn new() -> Self {
        Self {
            store: VecDeque::new(),
            input_values: VecDeque::new(),
            write_cursor: 0,
            first_staging_idx: 0,
            staging_product: None,
            first_ingestion_idx: 0,
            ingestion_product: None,
        }
    }

    /// Pushes a new element onto the back of the queue.
    ///
    /// # Time Complexity
    /// O(1) worst-case with at most 2 monoid multiplications.
    pub fn push(&mut self, value: M) {
        self.ingestion_product = Some(
            if let Some(ingestion_product) = self.ingestion_product.take() {
                ingestion_product.combine(&value)
            } else {
                value.clone()
            },
        );

        self.store.push_back(value.clone());
        self.input_values.push_back(value);

        self.maintain(false);
    }

    /// Removes and returns the element at the front of the queue.
    ///
    /// Returns `None` if the queue is empty.
    ///
    /// # Time Complexity
    /// O(1) worst-case with at most 1 monoid multiplication.
    pub fn pop(&mut self) -> Option<M> {
        let value = self.input_values.pop_front()?;
        self.store.pop_front();

        // When cursor is 0, it means everything is maintained.
        self.write_cursor = self.write_cursor.saturating_sub(1);

        // These will panic if invariants don't hold, we want to know about it.
        self.first_staging_idx -= 1;
        self.first_ingestion_idx -= 1;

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
        if self.store.is_empty() {
            return M::identity();
        }

        let mut ret = self.store[0].clone();

        if let Some(staging_product) = &self.staging_product {
            ret = ret.combine(staging_product);
        }
        if let Some(ingestion_product) = &self.ingestion_product {
            ret = ret.combine(ingestion_product);
        }
        ret
    }

    /// Returns the number of elements in the queue.
    pub fn len(&self) -> usize {
        self.store.len()
    }

    /// Returns `true` if the queue is empty.
    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }

    /// Returns a reference to the front element without removing it.
    ///
    /// Returns `None` if the queue is empty.
    pub fn peek_front(&self) -> Option<&M> {
        self.input_values.front()
    }

    /// Returns a reference to the back element.
    ///
    /// Returns `None` if the queue is empty.
    pub fn peek_back(&self) -> Option<&M> {
        self.input_values.back()
    }

    /// Clears the queue, removing all elements.
    pub fn clear(&mut self) {
        self.store.clear();
        self.input_values.clear();
        self.write_cursor = 0;
        self.first_staging_idx = 0;
        self.staging_product = None;
        self.first_ingestion_idx = 0;
        self.ingestion_product = None;
    }

    /// Performs incremental maintenance to balance the three sections.
    fn maintain(&mut self, for_pop: bool) {
        if self.write_cursor > 0 {
            self.advance(for_pop);
        }
        if self.write_cursor == 0 {
            self.promote();
        }
    }

    /// Advances the write cursor, computing suffix products.
    fn advance(&mut self, for_pop: bool) {
        // Check if we need to advance based on constraints
        if !for_pop {
            let ingestion_len = self.store.len() - self.first_ingestion_idx;
            let updated_suffix_len = self.first_ingestion_idx - self.write_cursor;
            if ingestion_len <= updated_suffix_len {
                // ingestion <= updated suffix list, we can stop
                println!("Skip advance write cursor");
                return;
            }
        } else {
            let work_left_in_staging = self
                .write_cursor
                .checked_sub(self.first_staging_idx)
                .unwrap_or(0);
            let old_excretion_len = self.first_staging_idx;
            if work_left_in_staging <= old_excretion_len {
                // work left in staging <= old excretion, we can stop
                println!("Skip advance write cursor");
                return;
            }
        }

        self.write_cursor -= 1;
        let idx = self.write_cursor;
        println!("Apply write cursor at {idx}");

        // Manipulate store to avoid clones and consume previous value.
        let owned_val = self.store.swap_remove_front(idx).unwrap();

        let update_val = if self.write_cursor < self.first_staging_idx {
            // Outside the staging list, update with staging product
            &self.staging_product.as_ref().unwrap()
        } else {
            // In the staging list, compute regular suffix product
            &self.store[idx]
        };

        let new_val = owned_val.combine(update_val);

        // Put value back into the store at idx
        self.store.push_front(new_val);
        if idx != 0 {
            self.store.swap(0, idx);
        }
    }

    /// Promotes ingestion list to staging list.
    fn promote(&mut self) {
        assert_eq!(self.write_cursor, 0);

        if self.first_staging_idx == self.store.len() {
            // Both staging & ingestion lists are empty - nothing to do.
            println!("No need for promotion");
            return;
        }

        if self.store.len() - self.first_ingestion_idx < self.first_ingestion_idx {
            // ingestion < excretion, we can wait before promoting
            // Keep staging area empty
            self.staging_product = None;
            self.first_staging_idx = self.first_ingestion_idx;
            println!("Skipping promotion");
            return;
        }

        // Promote ingestion list to staging list.
        self.staging_product = std::mem::replace(&mut self.ingestion_product, None);
        self.first_staging_idx = std::mem::replace(&mut self.first_ingestion_idx, self.store.len());

        if self.first_staging_idx == self.store.len() {
            // Staging is empty; write_cursor is already 0, nothing to do.
            println!("Promo: staging is empty");
            return;
        }
        // Set write cursor to the last item of the staging list.
        self.write_cursor = self.first_ingestion_idx - 1;

        if self.write_cursor == 0 {
            println!("Promo: extra");
            // Promote staging to excretion list immediately if it only has a single item.
            self.first_staging_idx = self.first_ingestion_idx;
            self.staging_product = None;
        } else {
            println!("Promo: regular");
        }
    }
}

impl<M: Monoid + Debug + PartialEq> FifoMonoid<M> {
    /// Check all internal state invariants
    pub fn check(&self) {
        // pop_idx                   first_ingestion    push_idx
        //   [ old excretion ] [ staging ] [ ingestion ]
        assert!(self.first_staging_idx <= self.first_ingestion_idx);
        assert!(self.first_ingestion_idx <= self.store.len());

        // Excretion list must be non-empty if there's at least one element.
        if !self.store.is_empty() {
            assert!(self.first_staging_idx > 0);

            // The write cursor is strictly inside the excretion list.
            assert!(self.write_cursor < max(self.first_ingestion_idx, 1));
        }

        // The ingestion list should have the raw values
        for i in self.first_ingestion_idx..self.store.len() {
            assert_eq!(self.store[i], self.input_values[i]);
        }
        // Same for unprocessed staging values
        for i in self.first_staging_idx..self.write_cursor {
            assert_eq!(self.store[i], self.input_values[i]);
        }

        // Make sure our suffix products have the expected values.

        // Computes the partial product for values [begin, end).
        let reference = |begin: usize, end: usize| {
            assert!(begin <= end);
            if begin == end {
                return None;
            }
            let val = self
                .input_values
                .range(begin..end)
                .fold(M::identity(), |old, item| old.combine(item));
            Some(val)
        };

        assert_eq!(
            reference(self.first_ingestion_idx, self.store.len()),
            self.ingestion_product,
            "ingestion product must match the product of the ingestion list"
        );
        assert_eq!(
            reference(self.first_staging_idx, self.first_ingestion_idx),
            self.staging_product,
            "staging product must match the product of the staging list"
        );

        for idx in self.write_cursor..self.first_ingestion_idx {
            assert_eq!(
                reference(idx, self.first_ingestion_idx).unwrap(),
                self.store[idx],
                "at or greater than write cursor: must have updated product idx={idx}"
            );
        }
        for idx in 0..min(self.write_cursor, self.first_staging_idx) {
            assert_eq!(
                reference(idx, self.first_staging_idx).unwrap(),
                self.store[idx],
                "old excretion, left of write cursor: must have old product idx={idx}"
            );
        }

        // Make sure the suffix product doesn't fall behind.
        assert!(
            self.store.len() - self.first_ingestion_idx <= self.first_ingestion_idx,
            "ingestion list <= excretion list"
        );
        assert!(
            self.first_staging_idx
                >= self
                    .write_cursor
                    .checked_sub(self.first_staging_idx)
                    .unwrap_or(0),
            "old ingestion list >= unupdated staging list"
        );
    }

    pub fn print_structure(&self) {
        println!("Store: {:?}", self.store);
        println!("Inputs: {:?}", self.input_values);
        println!(
            "staging: {}..{}; product={:?}",
            self.first_staging_idx, self.first_ingestion_idx, self.staging_product
        );
        println!(
            "ingest: {}..{}; product={:?}",
            self.first_ingestion_idx,
            self.store.len(),
            self.ingestion_product
        );
        println!("write_cursor: {}", self.write_cursor);
        println!("-----------------------------------------");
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

        fn combine(self, other: &Self) -> Self {
            Sum(self.0 + other.0)
        }
    }

    #[derive(Clone, Debug, PartialEq)]
    struct Max(i32);

    impl Monoid for Max {
        fn identity() -> Self {
            Max(i32::MIN)
        }

        fn combine(self, other: &Self) -> Self {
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
            queue.print_structure();
            queue.check();
        }

        let expected_sum = (n * (n - 1)) / 2;
        assert_eq!(queue.query(), Sum(expected_sum));
        queue.print_structure();
        queue.check();

        for i in 0..n / 2 {
            assert_eq!(queue.pop(), Some(Sum(i)));
            queue.print_structure();
            queue.check();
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
