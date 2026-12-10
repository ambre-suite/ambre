//! The records another writer left in the log are set apart first. Each
//! record left is then charged to the step whose window holds it.

use super::*;

/// Fills the temporary table `foreign_records` with the records between
/// `start` and `end` that the run did not write. The run writes only the
/// user relations of its own database. A transaction is foreign when none of
/// its blocks is one of those, and each of its records is foreign, its commit
/// included. A record with no transaction id is foreign when none of the
/// blocks it writes is the run's: a vacuum of a catalog, for example. A
/// transaction of the run may prune a catalog page on access, so a block
/// elsewhere alone does not make it foreign.
pub(super) async fn mark_foreign(conn: &mut sqlx::PgConnection, start: &str, end: &str) {
    sqlx::query(
        "CREATE TEMP TABLE foreign_records AS \
         WITH own AS ( \
             SELECT relfilenode FROM pg_class \
             WHERE oid >= 16384 AND relfilenode <> 0 \
         ), blocks AS ( \
             SELECT b.start_lsn, b.xid, \
                    b.reldatabase = (SELECT oid FROM pg_database WHERE datname = current_database()) \
                    AND b.relfilenode IN (SELECT relfilenode FROM own) AS mine \
             FROM pg_get_wal_block_info($1::pg_lsn, $2::pg_lsn) b \
         ), by_record AS ( \
             SELECT start_lsn, bool_or(mine) AS mine FROM blocks GROUP BY start_lsn \
         ), alien AS ( \
             SELECT xid FROM blocks WHERE xid <> '0'::xid GROUP BY xid HAVING NOT bool_or(mine) \
         ) \
         SELECT r.start_lsn AS lsn FROM pg_get_wal_records_info($1::pg_lsn, $2::pg_lsn) r \
         LEFT JOIN by_record k ON k.start_lsn = r.start_lsn \
         WHERE (r.xid <> '0'::xid AND r.xid IN (SELECT xid FROM alien)) \
            OR (r.xid = '0'::xid AND NOT k.mine)",
    )
    .bind(start)
    .bind(end)
    .execute(&mut *conn)
    .await
    .expect("the foreign records");
    sqlx::query("ANALYZE foreign_records")
        .execute(&mut *conn)
        .await
        .expect("an analyze");
}

/// Tags each WAL record and each block reference of the cycle with its step.
/// It prints the cost per delta by step, by relation and by bucket of time.
pub(super) async fn report_wal(
    pool: &sqlx::PgPool,
    marks: &[Mark],
    per_bucket: &BTreeMap<u64, u64>,
    start: &str,
    end: &str,
) -> Vec<StepCost> {
    let mut conn = pool.acquire().await.expect("a connection");
    sqlx::query(
        "CREATE TEMP TABLE marks (s pg_lsn PRIMARY KEY, e pg_lsn, step TEXT, bucket BIGINT)",
    )
    .execute(&mut *conn)
    .await
    .expect("the marks table");
    for chunk in marks.chunks(10_000) {
        let s: Vec<&str> = chunk.iter().map(|m| m.start.as_str()).collect();
        let e: Vec<&str> = chunk.iter().map(|m| m.end.as_str()).collect();
        let step: Vec<&str> = chunk.iter().map(|m| m.step.label()).collect();
        let bucket: Vec<i64> = chunk
            .iter()
            .map(|m| i64::try_from(m.bucket).unwrap_or(0))
            .collect();
        // Two windows that wrote nothing share a start; the first keeps it.
        sqlx::query(
            "INSERT INTO marks SELECT s::pg_lsn, e::pg_lsn, step, bucket \
             FROM UNNEST($1::TEXT[], $2::TEXT[], $3::TEXT[], $4::BIGINT[]) AS t(s, e, step, bucket) \
             WHERE s::pg_lsn < e::pg_lsn ON CONFLICT DO NOTHING",
        )
        .bind(&s)
        .bind(&e)
        .bind(&step)
        .bind(&bucket)
        .execute(&mut *conn)
        .await
        .expect("the marks");
    }
    sqlx::query("ANALYZE marks")
        .execute(&mut *conn)
        .await
        .expect("an analyze");

    let windows: Vec<(String, i64)> =
        sqlx::query_as("SELECT step, COUNT(*) FROM marks GROUP BY step ORDER BY step")
            .fetch_all(&mut *conn)
            .await
            .expect("the windows");
    let deltas: u64 = per_bucket.values().sum();
    let deltas = deltas as f64;

    mark_foreign(&mut conn, start, end).await;

    let tag = "LEFT JOIN LATERAL (SELECT m.e, m.step, m.bucket FROM marks m \
               WHERE m.s <= r.start_lsn ORDER BY m.s DESC LIMIT 1) w ON TRUE \
               LEFT JOIN foreign_records f ON f.lsn = r.start_lsn";
    let step = format!(
        "CASE WHEN f.lsn IS NOT NULL THEN '{FOREIGN}' \
              WHEN r.start_lsn < w.e THEN w.step ELSE '{BETWEEN}' END"
    );

    let by_step: Vec<(String, i64, i64, i64, i64)> = sqlx::query_as(&format!(
        "SELECT {step} AS step, COUNT(*), SUM(r.record_length)::BIGINT, \
                SUM(r.fpi_length)::BIGINT, COUNT(*) FILTER (WHERE r.fpi_length > 0) \
         FROM pg_get_wal_records_info($1::pg_lsn, $2::pg_lsn) r {tag} \
         GROUP BY 1 ORDER BY 1"
    ))
    .bind(start)
    .bind(end)
    .fetch_all(&mut *conn)
    .await
    .expect("the WAL records by step");
    println!();
    println!("WAL per delta, by step (records, bytes, of which full-page images):");
    println!(
        "{:<9} {:>8} {:>10} {:>10} {:>10} {:>10}",
        "step", "windows", "rec/delta", "B/delta", "fpiB/delta", "fpi/delta"
    );
    for (name, records, bytes, fpi, fpis) in &by_step {
        let windows = windows
            .iter()
            .find(|(s, _)| s == name)
            .map_or(0, |(_, n)| *n);
        println!(
            "{name:<9} {windows:>8} {:>10.2} {:>10.0} {:>10.0} {:>10.3}",
            *records as f64 / deltas,
            *bytes as f64 / deltas,
            *fpi as f64 / deltas,
            *fpis as f64 / deltas
        );
    }
    let all: (i64, i64) = by_step
        .iter()
        .fold((0, 0), |acc, r| (acc.0 + r.2, acc.1 + r.3));
    println!(
        "{:<9} {:>8} {:>10} {:>10.0} {:>10.0}",
        "total",
        "",
        "",
        all.0 as f64 / deltas,
        all.1 as f64 / deltas
    );

    let by_bucket: Vec<(i64, i64, i64)> = sqlx::query_as(&format!(
        "SELECT w.bucket, SUM(r.record_length)::BIGINT, SUM(r.fpi_length)::BIGINT \
         FROM pg_get_wal_records_info($1::pg_lsn, $2::pg_lsn) r {tag} \
         GROUP BY 1 ORDER BY 1"
    ))
    .bind(start)
    .bind(end)
    .fetch_all(&mut *conn)
    .await
    .expect("the WAL records by bucket");
    println!();
    println!("WAL per delta, by bucket of time since the checkpoint:");
    println!(
        "{:<7} {:>7} {:>10} {:>10}",
        "bucket", "deltas", "B/delta", "fpiB/delta"
    );
    for (bucket, bytes, fpi) in &by_bucket {
        let n = per_bucket
            .get(&u64::try_from(*bucket).unwrap_or(0))
            .copied()
            .unwrap_or(0)
            .max(1) as f64;
        println!(
            "{bucket:<7} {n:>7.0} {:>10.0} {:>10.0}",
            *bytes as f64 / n,
            *fpi as f64 / n
        );
    }

    let by_relation: Vec<(String, String, i64, i64, i64, i64, i64)> = sqlx::query_as(&format!(
        "SELECT {step} AS step, \
                COALESCE(c.relname, 'other:' || r.relfilenode::TEXT) AS relation, \
                COUNT(*), SUM(r.block_data_length)::BIGINT, SUM(r.block_fpi_length)::BIGINT, \
                COUNT(*) FILTER (WHERE r.block_fpi_length > 0), \
                COUNT(DISTINCT (r.relforknumber, r.relblocknumber)) \
         FROM pg_get_wal_block_info($1::pg_lsn, $2::pg_lsn) r {tag} \
         LEFT JOIN pg_class c ON c.relfilenode = r.relfilenode \
              AND r.reldatabase = (SELECT oid FROM pg_database WHERE datname = current_database()) \
         GROUP BY 1, 2 ORDER BY 1, 4 + 5 DESC"
    ))
    .bind(start)
    .bind(end)
    .fetch_all(&mut *conn)
    .await
    .expect("the WAL blocks by relation");
    println!();
    println!("WAL block references per delta, by step and relation:");
    println!(
        "{:<9} {:<46} {:>9} {:>9} {:>9} {:>9} {:>10}",
        "step", "relation", "refs", "dataB", "fpiB", "fpi", "blocks"
    );
    for (name, relation, refs, data, fpi, fpis, blocks) in &by_relation {
        if (*data + *fpi) as f64 / deltas < 1.0 && *refs as f64 / deltas < 0.01 {
            continue;
        }
        println!(
            "{name:<9} {relation:<46} {:>9.3} {:>9.0} {:>9.0} {:>9.3} {:>10}",
            *refs as f64 / deltas,
            *data as f64 / deltas,
            *fpi as f64 / deltas,
            *fpis as f64 / deltas,
            blocks
        );
    }

    let distinct: Vec<(String, i64)> = sqlx::query_as(
        "SELECT COALESCE(c.relname, 'other'), COUNT(DISTINCT (r.relfilenode, r.relforknumber, r.relblocknumber)) \
         FROM pg_get_wal_block_info($1::pg_lsn, $2::pg_lsn) r \
         LEFT JOIN pg_class c ON c.relfilenode = r.relfilenode \
              AND r.reldatabase = (SELECT oid FROM pg_database WHERE datname = current_database()) \
         GROUP BY 1 ORDER BY 2 DESC",
    )
    .bind(start)
    .bind(end)
    .fetch_all(&mut *conn)
    .await
    .expect("the distinct blocks");
    println!();
    println!("Distinct blocks the cycle modified, per delta (what the checkpoint writes):");
    let mut sum = 0i64;
    for (relation, blocks) in &distinct {
        sum += blocks;
        if *blocks as f64 / deltas >= 0.001 {
            println!("{relation:<46} {:>8.4} ({blocks})", *blocks as f64 / deltas);
        }
    }
    println!("{:<46} {:>8.4} ({sum})", "total", sum as f64 / deltas);

    by_step
        .into_iter()
        .map(|(step, _, bytes, fpi, _)| StepCost { step, bytes, fpi })
        .collect()
}
