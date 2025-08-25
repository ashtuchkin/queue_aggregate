use queue_aggregate::Monoid;
use quickcheck::{quickcheck, TestResult};

// Test monoids
#[derive(Clone, Debug, PartialEq)]
struct Sum(i64);

impl Monoid for Sum {
    fn identity() -> Self {
        Sum(0)
    }

    fn combine(self, other: &Self) -> Self {
        Sum(self.0.saturating_add(other.0))
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Product(i64);

impl Monoid for Product {
    fn identity() -> Self {
        Product(1)
    }

    fn combine(self, other: &Self) -> Self {
        Product(self.0.saturating_mul(other.0))
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Max(i64);

impl Monoid for Max {
    fn identity() -> Self {
        Max(i64::MIN)
    }

    fn combine(self, other: &Self) -> Self {
        Max(self.0.max(other.0))
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Min(i64);

impl Monoid for Min {
    fn identity() -> Self {
        Min(i64::MAX)
    }

    fn combine(self, other: &Self) -> Self {
        Min(self.0.min(other.0))
    }
}

#[derive(Clone, Debug, PartialEq)]
struct StringConcat(String);

impl Monoid for StringConcat {
    fn identity() -> Self {
        StringConcat(String::new())
    }

    fn combine(self, other: &Self) -> Self {
        StringConcat(format!("{}{}", self.0, other.0))
    }
}

// Pair monoid for testing complex compositions
#[derive(Clone, Debug, PartialEq)]
struct Pair<A: Monoid, B: Monoid>(A, B);

impl<A: Monoid, B: Monoid> Monoid for Pair<A, B> {
    fn identity() -> Self {
        Pair(A::identity(), B::identity())
    }

    fn combine(self, other: &Self) -> Self {
        Pair(self.0.combine(&other.0), self.1.combine(&other.1))
    }
}

// Property: Identity law - a.combine(identity) == a
fn prop_identity_law_sum(val: i64) -> bool {
    let a = Sum(val);
    let identity = Sum::identity();
    a.clone().combine(&identity) == a && identity.combine(&a) == a
}

fn prop_identity_law_product(val: i64) -> bool {
    let a = Product(val);
    let identity = Product::identity();
    a.clone().combine(&identity) == a && identity.combine(&a) == a
}

fn prop_identity_law_max(val: i64) -> bool {
    let a = Max(val);
    let identity = Max::identity();
    a.clone().combine(&identity) == a && identity.combine(&a) == a
}

fn prop_identity_law_min(val: i64) -> bool {
    let a = Min(val);
    let identity = Min::identity();
    a.clone().combine(&identity) == a && identity.combine(&a) == a
}

fn prop_identity_law_string(s: String) -> bool {
    let a = StringConcat(s);
    let identity = StringConcat::identity();
    a.clone().combine(&identity) == a && identity.combine(&a) == a
}

// Property: Associativity - a.combine(b.combine(c)) == (a.combine(b)).combine(c)
fn prop_associativity_sum(a: i32, b: i32, c: i32) -> bool {
    // Use i32 to reduce chance of overflow
    let x = Sum(a as i64);
    let y = Sum(b as i64);
    let z = Sum(c as i64);
    x.clone().combine(&y.clone().combine(&z)) == x.combine(&y).combine(&z)
}

fn prop_associativity_product(a: i8, b: i8, c: i8) -> bool {
    // Use i8 to avoid overflow issues
    let x = Product(a as i64);
    let y = Product(b as i64);
    let z = Product(c as i64);
    x.clone().combine(&y.clone().combine(&z)) == x.combine(&y).combine(&z)
}

fn prop_associativity_max(a: i64, b: i64, c: i64) -> bool {
    let x = Max(a);
    let y = Max(b);
    let z = Max(c);
    x.clone().combine(&y.clone().combine(&z)) == x.combine(&y).combine(&z)
}

fn prop_associativity_min(a: i64, b: i64, c: i64) -> bool {
    let x = Min(a);
    let y = Min(b);
    let z = Min(c);
    x.clone().combine(&y.clone().combine(&z)) == x.combine(&y).combine(&z)
}

fn prop_associativity_string(a: String, b: String, c: String) -> TestResult {
    // Limit string length to avoid memory issues
    if a.len() > 100 || b.len() > 100 || c.len() > 100 {
        return TestResult::discard();
    }

    let x = StringConcat(a);
    let y = StringConcat(b);
    let z = StringConcat(c);
    TestResult::from_bool(x.clone().combine(&y.clone().combine(&z)) == x.combine(&y).combine(&z))
}

// Property: Pair monoid preserves laws
fn prop_pair_identity(a: i64, b: i64) -> bool {
    let pair = Pair(Sum(a), Max(b));
    let identity = Pair::<Sum, Max>::identity();
    pair.clone().combine(&identity) == pair && identity.combine(&pair) == pair
}

fn prop_pair_associativity(a1: i32, b1: i32, a2: i32, b2: i32, a3: i32, b3: i32) -> bool {
    // Use i32 to reduce overflow chance
    let x = Pair(Sum(a1 as i64), Max(b1 as i64));
    let y = Pair(Sum(a2 as i64), Max(b2 as i64));
    let z = Pair(Sum(a3 as i64), Max(b3 as i64));
    x.clone().combine(&y.clone().combine(&z)) == x.combine(&y).combine(&z)
}

// Tests for identity laws
#[test]
fn test_identity_law_sum() {
    quickcheck(prop_identity_law_sum as fn(i64) -> bool);
}

#[test]
fn test_identity_law_product() {
    quickcheck(prop_identity_law_product as fn(i64) -> bool);
}

#[test]
fn test_identity_law_max() {
    quickcheck(prop_identity_law_max as fn(i64) -> bool);
}

#[test]
fn test_identity_law_min() {
    quickcheck(prop_identity_law_min as fn(i64) -> bool);
}

#[test]
fn test_identity_law_string() {
    quickcheck(prop_identity_law_string as fn(String) -> bool);
}

// Tests for associativity
#[test]
fn test_associativity_sum() {
    quickcheck(prop_associativity_sum as fn(i32, i32, i32) -> bool);
}

#[test]
fn test_associativity_product() {
    quickcheck(prop_associativity_product as fn(i8, i8, i8) -> bool);
}

#[test]
fn test_associativity_max() {
    quickcheck(prop_associativity_max as fn(i64, i64, i64) -> bool);
}

#[test]
fn test_associativity_min() {
    quickcheck(prop_associativity_min as fn(i64, i64, i64) -> bool);
}

#[test]
fn test_associativity_string() {
    quickcheck(prop_associativity_string as fn(String, String, String) -> TestResult);
}

// Tests for pair monoid
#[test]
fn test_pair_identity() {
    quickcheck(prop_pair_identity as fn(i64, i64) -> bool);
}

#[test]
fn test_pair_associativity() {
    quickcheck(prop_pair_associativity as fn(i32, i32, i32, i32, i32, i32) -> bool);
}

// Additional monoid examples

// Boolean AND monoid
#[derive(Clone, Debug, PartialEq)]
struct All(bool);

impl Monoid for All {
    fn identity() -> Self {
        All(true)
    }

    fn combine(self, other: &Self) -> Self {
        All(self.0 && other.0)
    }
}

// Boolean OR monoid
#[derive(Clone, Debug, PartialEq)]
struct Any(bool);

impl Monoid for Any {
    fn identity() -> Self {
        Any(false)
    }

    fn combine(self, other: &Self) -> Self {
        Any(self.0 || other.0)
    }
}

#[test]
fn test_boolean_monoids() {
    // Test All monoid
    assert_eq!(All(true).combine(&All(true)), All(true));
    assert_eq!(All(true).combine(&All(false)), All(false));
    assert_eq!(All(false).combine(&All(true)), All(false));
    assert_eq!(All(false).combine(&All(false)), All(false));
    assert_eq!(All(true).combine(&All::identity()), All(true));

    // Test Any monoid
    assert_eq!(Any(true).combine(&Any(true)), Any(true));
    assert_eq!(Any(true).combine(&Any(false)), Any(true));
    assert_eq!(Any(false).combine(&Any(true)), Any(true));
    assert_eq!(Any(false).combine(&Any(false)), Any(false));
    assert_eq!(Any(false).combine(&Any::identity()), Any(false));
}
