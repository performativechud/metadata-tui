//! Criterion benchmark harness (baseline placeholder — extended per scenario).

use criterion::{criterion_group, criterion_main, Criterion};
use sha2::{Digest, Sha256};

fn criterion_benchmark(c: &mut Criterion) {
    c.bench_function("sha256_small", |b| {
        b.iter(|| {
            let mut h = Sha256::new();
            h.update(b"hello world");
            h.finalize()
        })
    });
}

criterion_group!(benches, criterion_benchmark);
criterion_main!(benches);
