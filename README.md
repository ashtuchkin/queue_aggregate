# fifo_monoid

A Rust library implementing a FIFO queue augmented with monoid operations, allowing efficient computation of aggregate values over all elements in the queue.

Based on the algorithm described in ["Monoid-augmented FIFOs for worst-case constant time windowed aggregates"](https://pvk.ca/Blog/2025/08/19/monoid-augmented-fifos/).

## Overview

`fifo_monoid` provides a data structure that combines a FIFO queue with monoid operations, enabling:
- **Constant-time operations**: Push, pop, and query operations all run in worst-case O(1) time
- **Efficient aggregation**: Compute the monoid product over all elements without iterating through the queue
- **Flexible monoid support**: Works with any associative binary operation (no inverse required)

## Use Cases

- **Streaming analytics**: Compute aggregates over sliding windows of data
- **Real-time monitoring**: Track metrics like latency percentiles, error rates, or traffic patterns
- **Statistical computations**: Maintain running statistics over recent data points
- **Top-K tracking**: Keep track of the most frequent or largest elements in a window

## Example Applications

- **Latency monitoring**: Track p99 latency over the last N requests
- **Error rate calculation**: Monitor error percentage in a rolling time window
- **Traffic analysis**: Identify heavy hitters or frequent patterns in network traffic
- **Financial indicators**: Calculate moving averages or other windowed financial metrics

## Design Features

The implementation uses a three-section design:
1. **Excretion list**: Old elements ready to be popped
2. **Staging list**: Middle section with incrementally maintained suffix products
3. **Ingestion list**: Newly pushed elements

This design ensures:
- At most 2 monoid multiplications per push
- At most 1 monoid multiplication per pop
- At most 2 monoid multiplications per query
- All operations maintain worst-case constant time complexity

## Basic Usage

```rust
use fifo_monoid::{FifoMonoid, Monoid};

// Example with Sum monoid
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

fn main() {
    let mut queue = FifoMonoid::<Sum>::new();
    
    // Push elements
    queue.push(Sum(5));
    queue.push(Sum(3));
    queue.push(Sum(7));
    
    // Query aggregate (sum of all elements)
    assert_eq!(queue.query(), Sum(15));
    
    // Pop element
    assert_eq!(queue.pop(), Some(Sum(5)));
    
    // Query again
    assert_eq!(queue.query(), Sum(10));
}
```

## Supported Monoids

Any type implementing the `Monoid` trait can be used:
- **Numeric aggregates**: Sum, Product, Min, Max
- **Statistical measures**: Sample variance, quantile sketches
- **Set operations**: Union, intersection (with appropriate representations)
- **Custom monoids**: Any associative binary operation with identity

## Performance Guarantees

| Operation | Time Complexity | Monoid Operations |
|-----------|----------------|-------------------|
| `push`    | O(1) worst-case | ≤ 2 multiplications |
| `pop`     | O(1) worst-case | ≤ 1 multiplication |
| `query`   | O(1) worst-case | ≤ 2 multiplications |
| `len`     | O(1) worst-case | 0 multiplications |
| `is_empty`| O(1) worst-case | 0 multiplications |

## License

[MIT](LICENSE) OR [Apache-2.0](LICENSE-APACHE)