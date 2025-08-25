use std::collections::BTreeSet;

use queue_aggregate::{monoids::*, FifoMonoid};

#[test]
fn test_mean_monoid() {
    let mut fifo = FifoMonoid::<Mean>::new();

    fifo.push(Mean::new(10.0));
    fifo.push(Mean::new(20.0));
    fifo.push(Mean::new(30.0));

    let result = fifo.query();
    assert_eq!(result.average(), Some(20.0));

    fifo.pop();
    let result = fifo.query();
    assert_eq!(result.average(), Some(25.0));
}

#[test]
fn test_topk_monoid() {
    let mut fifo = FifoMonoid::<TopK<i32, 3>>::new();

    fifo.push(TopK::single(5));
    fifo.push(TopK::single(2));
    fifo.push(TopK::single(8));
    fifo.push(TopK::single(1));
    fifo.push(TopK::single(9));

    let result = fifo.query();
    assert_eq!(result.values(), &BTreeSet::from([9, 8, 5]));
}

#[test]
fn test_frequency_map() {
    let mut fifo = FifoMonoid::<FrequencyMap>::new();

    fifo.push(FrequencyMap::new("apple".to_string()));
    fifo.push(FrequencyMap::new("banana".to_string()));
    fifo.push(FrequencyMap::new("apple".to_string()));
    fifo.push(FrequencyMap::new("apple".to_string()));
    fifo.push(FrequencyMap::new("banana".to_string()));

    let result = fifo.query();
    assert_eq!(result.get_count("apple"), 3);
    assert_eq!(result.get_count("banana"), 2);
    assert_eq!(
        result.most_frequent().map(|(k, v)| (k.as_str(), v)),
        Some(("apple", 3))
    );
}

#[test]
fn test_best_monoid() {
    let mut fifo = FifoMonoid::<Best<i32>>::new();

    fifo.push(Best::new(5));
    fifo.push(Best::new(2));
    fifo.push(Best::new(8));
    fifo.push(Best::new(3));

    let result = fifo.query();
    assert_eq!(result.get_value(), Some(&8));
}
