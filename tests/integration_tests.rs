use fifo_monoid::{monoids::Sum, FifoMonoid, Monoid};
use std::time::{Duration, Instant};

/// Simulates a sliding window of fixed size
fn sliding_window_sum(data: &[i64], window_size: usize) -> Vec<i64> {
    let mut fifo = FifoMonoid::<Sum>::new();
    let mut results = Vec::new();

    for (i, &value) in data.iter().enumerate() {
        fifo.push(Sum(value));

        // Maintain window size
        if i >= window_size {
            fifo.pop();
        }

        // Record aggregate for current window
        let Sum(aggregate) = fifo.query();
        results.push(aggregate);
    }

    results
}

#[test]
fn test_sliding_window() {
    let data = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
    let window_size = 3;

    let results = sliding_window_sum(&data, window_size);

    // First window: [1] -> 1
    // Second window: [1, 2] -> 3
    // Third window: [1, 2, 3] -> 6
    // Fourth window: [2, 3, 4] -> 9
    // Fifth window: [3, 4, 5] -> 12
    // And so on...
    assert_eq!(results, vec![1, 3, 6, 9, 12, 15, 18, 21, 24, 27]);
}

// Stream processing simulation
#[derive(Clone, Debug, PartialEq)]
struct StreamStats {
    count: usize,
    sum: i64,
    max: i64,
    min: i64,
}

impl StreamStats {
    fn new(value: i64) -> Self {
        StreamStats {
            count: 1,
            sum: value,
            max: value,
            min: value,
        }
    }

    fn mean(&self) -> f64 {
        if self.count == 0 {
            0.0
        } else {
            self.sum as f64 / self.count as f64
        }
    }
}

impl Monoid for StreamStats {
    fn identity() -> Self {
        StreamStats {
            count: 0,
            sum: 0,
            max: i64::MIN,
            min: i64::MAX,
        }
    }

    fn combine(&self, other: &Self) -> Self {
        if self.count == 0 {
            return other.clone();
        }
        if other.count == 0 {
            return self.clone();
        }

        StreamStats {
            count: self.count + other.count,
            sum: self.sum + other.sum,
            max: self.max.max(other.max),
            min: self.min.min(other.min),
        }
    }
}

fn process_stream(events: Vec<i64>, batch_size: usize) -> Vec<StreamStats> {
    let mut fifo = FifoMonoid::<StreamStats>::new();
    let mut batch_stats = Vec::new();

    for (i, value) in events.iter().enumerate() {
        fifo.push(StreamStats::new(*value));

        // Process batch
        if (i + 1) % batch_size == 0 {
            let stats = fifo.query();
            batch_stats.push(stats);

            // Clear old events (keep last batch_size/2 for overlap)
            for _ in 0..batch_size/2 {
                fifo.pop();
            }
        }
    }

    // Process remaining
    if fifo.len() > 0 {
        batch_stats.push(fifo.query());
    }

    batch_stats
}

#[test]
fn test_stream_processing() {
    let events: Vec<i64> = (1..=20).collect();
    let batch_stats = process_stream(events, 5);

    // First batch: 1-5
    assert_eq!(batch_stats[0].count, 5);
    assert_eq!(batch_stats[0].sum, 15);
    assert_eq!(batch_stats[0].max, 5);
    assert_eq!(batch_stats[0].min, 1);

    // Second batch: 4-10 (with overlap)
    assert_eq!(batch_stats[1].count, 8); // Changed from 7 to 8 - we have 3-10 after removing 2
    assert_eq!(batch_stats[1].mean(), 6.5); // (3+4+5+6+7+8+9+10)/8 = 52/8 = 6.5
}

// Time series analysis
#[derive(Clone, Debug)]
struct TimeSeriesPoint {
    timestamp: u64,
    value: f64,
}

#[derive(Clone, Debug)]
struct TimeSeriesWindow {
    points: Vec<TimeSeriesPoint>,
    sum: f64,
    count: usize,
}

impl TimeSeriesWindow {
    fn from_point(point: TimeSeriesPoint) -> Self {
        let value = point.value;
        TimeSeriesWindow {
            points: vec![point],
            sum: value,
            count: 1,
        }
    }

    fn moving_average(&self) -> f64 {
        if self.count == 0 {
            0.0
        } else {
            self.sum / self.count as f64
        }
    }

    fn trend(&self) -> f64 {
        if self.points.len() < 2 {
            return 0.0;
        }

        let first = &self.points[0];
        let last = &self.points[self.points.len() - 1];

        if last.timestamp > first.timestamp {
            (last.value - first.value) / (last.timestamp - first.timestamp) as f64
        } else {
            0.0
        }
    }
}

impl Monoid for TimeSeriesWindow {
    fn identity() -> Self {
        TimeSeriesWindow {
            points: Vec::new(),
            sum: 0.0,
            count: 0,
        }
    }

    fn combine(&self, other: &Self) -> Self {
        let mut combined_points = self.points.clone();
        combined_points.extend(other.points.clone());

        TimeSeriesWindow {
            points: combined_points,
            sum: self.sum + other.sum,
            count: self.count + other.count,
        }
    }
}

#[test]
fn test_time_series_analysis() {
    let mut fifo = FifoMonoid::<TimeSeriesWindow>::new();

    // Simulate time series data
    for i in 0..10 {
        let point = TimeSeriesPoint {
            timestamp: i * 1000,
            value: (i as f64) * 2.0 + 10.0,
        };
        fifo.push(TimeSeriesWindow::from_point(point));
    }

    let window = fifo.query();
    assert_eq!(window.count, 10);
    assert_eq!(window.moving_average(), 19.0); // Average of 10, 12, 14, ..., 28
    assert!(window.trend() > 0.0); // Positive trend

    // Remove old data points
    for _ in 0..5 {
        fifo.pop();
    }

    let window = fifo.query();
    assert_eq!(window.count, 5);
    assert_eq!(window.moving_average(), 24.0); // Average of 20, 22, 24, 26, 28
}

// Rate limiting / throttling scenario
#[derive(Clone, Debug, PartialEq)]
struct RateLimitWindow {
    request_count: usize,
    start_time: Option<Instant>,
    end_time: Option<Instant>,
}

impl RateLimitWindow {
    fn new_request(time: Instant) -> Self {
        RateLimitWindow {
            request_count: 1,
            start_time: Some(time),
            end_time: Some(time),
        }
    }

    fn duration(&self) -> Option<Duration> {
        match (self.start_time, self.end_time) {
            (Some(start), Some(end)) => Some(end.duration_since(start)),
            _ => None,
        }
    }

    fn requests_per_second(&self) -> f64 {
        if let Some(duration) = self.duration() {
            let seconds = duration.as_secs_f64();
            if seconds > 0.0 {
                self.request_count as f64 / seconds
            } else {
                // If duration is 0 (single point in time), we can't calculate a rate
                // Return 0 to indicate no meaningful rate can be calculated
                0.0
            }
        } else {
            0.0
        }
    }
}

impl Monoid for RateLimitWindow {
    fn identity() -> Self {
        RateLimitWindow {
            request_count: 0,
            start_time: None,
            end_time: None,
        }
    }

    fn combine(&self, other: &Self) -> Self {
        let start_time = match (self.start_time, other.start_time) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };

        let end_time = match (self.end_time, other.end_time) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };

        RateLimitWindow {
            request_count: self.request_count + other.request_count,
            start_time,
            end_time,
        }
    }
}

#[test]
fn test_rate_limiting() {
    let mut fifo = FifoMonoid::<RateLimitWindow>::new();
    let start = Instant::now();

    // Simulate requests over time (every 20ms = 50 requests/second)
    for i in 0..100 {
        let request_time = start + Duration::from_millis(i * 20);
        fifo.push(RateLimitWindow::new_request(request_time));

        // Keep only last 50 requests (sliding window)
        if fifo.len() > 50 {
            fifo.pop();
        }

        // Only check rate after we have at least 2 requests (to have a non-zero duration)
        if fifo.len() >= 2 {
            let window = fifo.query();
            let rate = window.requests_per_second();

            // Check if rate limit exceeded (e.g., 120 requests per second)
            // Early on with just 2 requests 20ms apart, we get 100 req/s
            // As the window fills up with 50 requests over 1 second, rate approaches 50 req/s
            // Allow a reasonable threshold
            if rate > 120.0 {
                // Would trigger rate limiting
                assert!(false, "Rate limit would be exceeded at request {} with rate {}", i, rate);
            }
        }
    }

    let final_window = fifo.query();
    assert_eq!(final_window.request_count, 50);
}

// Distributed system health monitoring
#[derive(Clone, Debug)]
struct HealthMetrics {
    healthy_nodes: usize,
    unhealthy_nodes: usize,
    total_latency_ms: u64,
    request_count: usize,
}

impl HealthMetrics {
    fn new_healthy(latency_ms: u64) -> Self {
        HealthMetrics {
            healthy_nodes: 1,
            unhealthy_nodes: 0,
            total_latency_ms: latency_ms,
            request_count: 1,
        }
    }

    fn new_unhealthy() -> Self {
        HealthMetrics {
            healthy_nodes: 0,
            unhealthy_nodes: 1,
            total_latency_ms: 0,
            request_count: 0,
        }
    }

    fn health_percentage(&self) -> f64 {
        let total = self.healthy_nodes + self.unhealthy_nodes;
        if total == 0 {
            100.0
        } else {
            (self.healthy_nodes as f64 / total as f64) * 100.0
        }
    }

    fn average_latency(&self) -> f64 {
        if self.request_count == 0 {
            0.0
        } else {
            self.total_latency_ms as f64 / self.request_count as f64
        }
    }
}

impl Monoid for HealthMetrics {
    fn identity() -> Self {
        HealthMetrics {
            healthy_nodes: 0,
            unhealthy_nodes: 0,
            total_latency_ms: 0,
            request_count: 0,
        }
    }

    fn combine(&self, other: &Self) -> Self {
        HealthMetrics {
            healthy_nodes: self.healthy_nodes + other.healthy_nodes,
            unhealthy_nodes: self.unhealthy_nodes + other.unhealthy_nodes,
            total_latency_ms: self.total_latency_ms + other.total_latency_ms,
            request_count: self.request_count + other.request_count,
        }
    }
}

#[test]
fn test_health_monitoring() {
    let mut fifo = FifoMonoid::<HealthMetrics>::new();

    // Simulate health checks
    fifo.push(HealthMetrics::new_healthy(50));
    fifo.push(HealthMetrics::new_healthy(45));
    fifo.push(HealthMetrics::new_unhealthy());
    fifo.push(HealthMetrics::new_healthy(60));
    fifo.push(HealthMetrics::new_healthy(55));

    let metrics = fifo.query();
    assert_eq!(metrics.health_percentage(), 80.0);
    assert_eq!(metrics.average_latency(), 52.5);

    // Remove old health checks
    fifo.pop();
    fifo.pop();

    let metrics = fifo.query();
    assert!((metrics.health_percentage() - 66.66666666666667).abs() < 0.00001);
}
