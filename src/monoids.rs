use crate::Monoid;
use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};

// Statistical monoids

/// Sum monoid
#[derive(Clone, Debug, PartialEq)]
pub struct Sum(pub i64);

impl Monoid for Sum {
    fn identity() -> Self {
        Self(0)
    }

    fn combine(self, other: &Self) -> Self {
        Self(self.0 + other.0)
    }
}

// TODO: Max, Min, Product, List, StringConcat.

/// Mean calculation using (sum, count) pairs
#[derive(Clone, Debug, PartialEq)]
pub struct Mean {
    sum: f64,
    count: usize,
}

impl Mean {
    pub fn new(value: f64) -> Self {
        Mean {
            sum: value,
            count: 1,
        }
    }

    pub fn average(&self) -> Option<f64> {
        if self.count == 0 {
            None
        } else {
            Some(self.sum / self.count as f64)
        }
    }
}

impl From<f64> for Mean {
    fn from(value: f64) -> Self {
        Mean {
            sum: value,
            count: 1,
        }
    }
}

impl Monoid for Mean {
    fn identity() -> Self {
        Mean { sum: 0.0, count: 0 }
    }

    fn combine(mut self, other: &Self) -> Self {
        self.sum += other.sum;
        self.count += other.count;
        self
    }
}

/// Top-K tracking monoid
#[derive(Clone, Debug, PartialEq)]
pub struct TopK<T: Clone + Ord + std::fmt::Debug, const K: usize>(BTreeSet<T>);

impl<T: Clone + Ord + std::fmt::Debug, const K: usize> TopK<T, K> {
    pub fn new() -> Self {
        TopK(BTreeSet::new())
    }

    pub fn single(value: T) -> Self {
        TopK(BTreeSet::from([value]))
    }

    pub fn values(&self) -> &BTreeSet<T> {
        &self.0
    }
}

impl<T: Clone + Ord + std::fmt::Debug, const K: usize> Monoid for TopK<T, K> {
    fn identity() -> Self {
        TopK::new()
    }

    fn combine(mut self, other: &Self) -> Self {
        // Merge
        for val in &other.0 {
            self.0.insert(val.clone());
        }

        // Keep only the largest K elements
        while self.0.len() > K {
            self.0.pop_first();
        }

        self
    }
}

/// Frequency counting monoid using HashMap
#[derive(Clone, Debug, PartialEq)]
pub struct FrequencyMap {
    counts: HashMap<String, usize>,
}

impl FrequencyMap {
    pub fn new(key: String) -> Self {
        let mut counts = HashMap::new();
        counts.insert(key, 1);
        FrequencyMap { counts }
    }

    pub fn get_count(&self, key: &str) -> usize {
        self.counts.get(key).copied().unwrap_or(0)
    }

    pub fn most_frequent(&self) -> Option<(&String, usize)> {
        self.counts
            .iter()
            .max_by_key(|(_, &count)| count)
            .map(|(k, &v)| (k, v))
    }
}

impl Monoid for FrequencyMap {
    fn identity() -> Self {
        FrequencyMap {
            counts: HashMap::new(),
        }
    }

    fn combine(mut self, other: &Self) -> Self {
        for (key, count) in &other.counts {
            *self.counts.entry(key.clone()).or_insert(0) += count;
        }
        self
    }
}

/// Best monoid (returns the largest of values)
#[derive(Clone, Debug, PartialEq)]
pub struct Best<T: Clone + Ord> {
    value: Option<T>,
}

impl<T: Clone + Ord> Best<T> {
    pub fn new(value: T) -> Self {
        Best { value: Some(value) }
    }

    pub fn get_value(&self) -> Option<&T> {
        self.value.as_ref()
    }
}

impl<T: Clone + Ord + std::fmt::Debug> Monoid for Best<T> {
    fn identity() -> Self {
        Best { value: None }
    }

    fn combine(mut self, other: &Self) -> Self {
        let Some(v2) = &other.value else {
            return self;
        };

        if self
            .value
            .as_ref()
            .is_none_or(|v1| v1.cmp(v2) == Ordering::Less)
        {
            self.value = Some(v2.clone());
        }
        self
    }
}
