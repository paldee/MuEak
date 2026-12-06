//! Readable Markdown report of a dcert-A run (verdict + audit). The JSON verdict is the machine-readable form (`serde_json::to_string_pretty`).
use crate::audit::{AuditReport, CellKind};
use crate::dcert_a::*;
use std::fmt::Write;

pub fn markdown(r: &AResult, a: Option<&AuditReport>) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "# dcert-A report\n");
    let _ = writeln!(s, "Mode `{}`, key `{}`, tau {}, margin {:.2}/{:.2} on >= {} distinguishing rows.\n", r.mode, r.key, r.params.tau, r.params.agree, r.params.rival_max, r.params.min_d);
    let _ = writeln!(
        s,
        "Columns: {} PASS, {} REPAIR, {} REFUSE.\n",
        r.count(ADecision::Pass),
        r.count(ADecision::Repair),
        r.count(ADecision::Refuse)
    );
    let _ = writeln!(s, "## Repairs\n");
    let reps: Vec<&AColumn> = r.columns.iter().filter(|c| c.decision == ADecision::Repair).collect();
    if reps.is_empty() {
        let _ = writeln!(s, "none\n");
    } else {
        let _ = writeln!(s, "| column | explanation | conflicts | nearest rival (|D|, h only, rival only) |\n|---|---|---|---|");
        for c in reps {
            let rv = match (&c.rival, c.distinguishing) {
                (Some(x), Some(d)) => format!("{x} ({}, {}, {})", d.0, d.1, d.2),
                _ => "-".into(),
            };
            let _ = writeln!(s, "| {} | {} | {:.3}% of {} | {} |", c.column, c.description, 100.0 * c.conflict_rate, c.m_witness, rv);
        }
        let _ = writeln!(s, "\nThe repair view is in `repair.sql` (view `batch__repaired`).\n");
    }
    let _ = writeln!(s, "## Refusals\n");
    let refs: Vec<&AColumn> = r.columns.iter().filter(|c| c.decision == ADecision::Refuse).collect();
    if refs.is_empty() {
        let _ = writeln!(s, "none\n");
    } else {
        let _ = writeln!(s, "| column | class | why | what would resolve it |\n|---|---|---|---|");
        for c in refs {
            let cl = c.class.unwrap();
            let _ = writeln!(s, "| {} | {} | {} | {} |", c.column, cl.name(), c.note.replace('|', "/"), cl.resolve_hint());
        }
        let _ = writeln!(s);
    }
    if let Some(a) = a {
        let _ = writeln!(s, "## Audit: changes on records whose version fields did not move\n");
        let _ = writeln!(
            s,
            "Edit clock `{}`. Joined records {}, edited {}, unedited {}. Unedited records with a changed cell (U1): {} ({:.3}%); with no version field moved (U2): {}; U1 records whose `last_updated_t` moved: {}.\n",
            a.cfg.edit_clock.join(","),
            a.joined,
            a.edited_records,
            a.unedited_records,
            a.u1_records,
            100.0 * a.u1_records as f64 / a.unedited_records.max(1) as f64,
            a.u2_records,
            a.u1_records_updated_t_moved
        );
        let kinds: Vec<String> = CellKind::ALL.iter().map(|k| format!("{} {}", k.name(), a.by_kind.get(k.name()).copied().unwrap_or(0))).collect();
        let _ = writeln!(s, "U1 cells by kind: {}.\n", kinds.join(", "));
        let _ = writeln!(s, "| column | changed | on edited | U1 | U2 | main kinds | example (key: old -> new) |\n|---|---|---|---|---|---|---|");
        let mut fs: Vec<_> = a.fields.iter().filter(|f| f.u1 > 0).collect();
        fs.sort_by(|x, y| y.u1.cmp(&x.u1));
        for f in fs {
            let mk: Vec<String> = f.by_kind.iter().map(|(k, v)| format!("{k} {v}")).collect();
            let ex = f.examples.first().map(|e| format!("{}: {} -> {}", e.1, e.2, e.3)).unwrap_or_default();
            let _ = writeln!(s, "| {} | {} | {} | {} | {} | {} | {} |", f.column, f.changed, f.changed_on_edited, f.u1, f.u2, mk.join(", "), ex);
        }
        let _ = writeln!(s, "\nEffect of the unexplained residual on registered queries: not computed in this version.");
    }
    s
}
