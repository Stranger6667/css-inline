use codspeed_criterion_compat::{black_box, criterion_group, criterion_main, Criterion};
use css_inline::{inline_to, CssInliner, KeepUninlinedCss, TemplateSyntax};
use std::fs;

#[derive(serde::Deserialize, Debug)]
struct Benchmark {
    name: String,
    html: String,
}

fn inlining(c: &mut Criterion) {
    let benchmarks_str = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../benchmarks/benchmarks.json"
    ))
    .expect("Failed to load benchmarks");
    let benchmarks: Vec<Benchmark> =
        serde_json::from_str(&benchmarks_str).expect("Failed to load benchmarks");
    for benchmark in benchmarks.iter() {
        let html = black_box(&benchmark.html);
        c.bench_function(&benchmark.name, |b| {
            let mut output = Vec::with_capacity(
                (html.len() as f64 * 1.5).min(usize::MAX as f64).round() as usize,
            );
            b.iter(|| {
                inline_to(html, &mut output).expect("Inlining failed");
                output.clear();
            })
        });
    }
}

fn inlining_remove_selectors(c: &mut Criterion) {
    let benchmarks_str = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../benchmarks/benchmarks.json"
    ))
    .expect("Failed to load benchmarks");
    let benchmarks: Vec<Benchmark> =
        serde_json::from_str(&benchmarks_str).expect("Failed to load benchmarks");
    let inliner = CssInliner::options()
        .keep_uninlined_css(KeepUninlinedCss::All)
        .build();
    for benchmark in benchmarks.iter() {
        let html = black_box(&benchmark.html);
        c.bench_function(&format!("{}_remove_selectors", benchmark.name), |b| {
            let mut output = Vec::with_capacity(
                (html.len() as f64 * 1.5).min(usize::MAX as f64).round() as usize,
            );
            b.iter(|| {
                inliner
                    .inline_to(html, &mut output)
                    .expect("Inlining failed");
                output.clear();
            })
        });
    }
}

fn inlining_resolve_css_variables(c: &mut Criterion) {
    let benchmarks_str = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../benchmarks/variables.json"
    ))
    .expect("Failed to load benchmarks");
    let benchmarks: Vec<Benchmark> =
        serde_json::from_str(&benchmarks_str).expect("Failed to load benchmarks");
    let inliner = CssInliner::options().resolve_css_variables(true).build();
    for benchmark in benchmarks.iter() {
        let html = black_box(&benchmark.html);
        c.bench_function(&benchmark.name, |b| {
            let mut output = Vec::with_capacity(
                (html.len() as f64 * 1.5).min(usize::MAX as f64).round() as usize,
            );
            b.iter(|| {
                inline_to(html, &mut output).expect("Inlining failed");
                output.clear();
            })
        });
        c.bench_function(&format!("{}_resolve_css_variables", benchmark.name), |b| {
            let mut output = Vec::with_capacity(
                (html.len() as f64 * 1.5).min(usize::MAX as f64).round() as usize,
            );
            b.iter(|| {
                inliner
                    .inline_to(html, &mut output)
                    .expect("Inlining failed");
                output.clear();
            })
        });
    }
}

fn inlining_templates(c: &mut Criterion) {
    let benchmarks_str = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../benchmarks/templates.json"
    ))
    .expect("Failed to load benchmarks");
    let benchmarks: Vec<Benchmark> =
        serde_json::from_str(&benchmarks_str).expect("Failed to load benchmarks");
    let inliner = CssInliner::options()
        .template_syntax([TemplateSyntax::Handlebars, TemplateSyntax::Jinja])
        .build();
    for benchmark in benchmarks.iter() {
        let html = black_box(&benchmark.html);
        c.bench_function(&benchmark.name, |b| {
            let mut output = Vec::with_capacity(
                (html.len() as f64 * 1.5).min(usize::MAX as f64).round() as usize,
            );
            b.iter(|| {
                inline_to(html, &mut output).expect("Inlining failed");
                output.clear();
            })
        });
        c.bench_function(&format!("{}_template_syntax", benchmark.name), |b| {
            let mut output = Vec::with_capacity(
                (html.len() as f64 * 1.5).min(usize::MAX as f64).round() as usize,
            );
            b.iter(|| {
                inliner
                    .inline_to(html, &mut output)
                    .expect("Inlining failed");
                output.clear();
            })
        });
    }
}

criterion_group!(
    benches,
    inlining,
    inlining_remove_selectors,
    inlining_resolve_css_variables,
    inlining_templates
);
criterion_main!(benches);
