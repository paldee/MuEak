// usage: naive_runner OLD NEW KEY  -> prints per-column decisions for tau 0.05 and 0.01 (frozen naive arm, no tuning)
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let rs = dc_engine::naive::naive_check_multi(&a[1], &a[2], &a[3], &[0.05, 0.01])?;
    for (t, r) in [0.05, 0.01].iter().zip(rs.iter()) {
        for c in &r.columns {
            println!("tau={}\t{}\t{:?}\t{}\t{:.4}\t{}", t, c.column, c.decision, c.description, c.conflict_rate, c.m);
        }
    }
    Ok(())
}
