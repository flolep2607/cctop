use std::io::{Read, Write};
use std::time::Instant;
use zstd::zstd_safe::CParameter;
fn walk(d: &std::path::Path, o: &mut Vec<std::path::PathBuf>) {
    let mut v: Vec<_> = std::fs::read_dir(d)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    v.sort();
    for p in v {
        if p.is_dir() {
            walk(&p, o)
        } else if p.extension().is_some_and(|e| e == "jsonl") {
            o.push(p)
        }
    }
}
fn main() {
    for dir in std::env::args().skip(1) {
        let mut fs = Vec::new();
        walk(dir.as_ref(), &mut fs);
        let bufs: Vec<Vec<u8>> = fs.iter().map(|f| std::fs::read(f).unwrap()).collect();
        let total: usize = bufs.iter().map(Vec::len).sum();
        let t = Instant::now();
        let nine: usize = bufs
            .iter()
            .map(|b| zstd::bulk::compress(b, 9).unwrap().len())
            .sum();
        println!(
            "files {} raw {} KB  single-9 {} KB {:.2}% {:?}",
            bufs.len(),
            total >> 10,
            nine >> 10,
            100.0 * nine as f64 / total as f64,
            t.elapsed()
        );
        for (lvl, w) in [
            (9, 27),
            (15, 27),
            (19, 23),
            (19, 25),
            (19, 26),
            (19, 27),
            (22, 27),
        ] {
            let t = Instant::now();
            let mut e = zstd::Encoder::new(Vec::new(), lvl).unwrap();
            e.set_parameter(CParameter::WindowLog(w)).unwrap();
            e.set_parameter(CParameter::EnableLongDistanceMatching(true))
                .unwrap();
            for b in &bufs {
                e.write_all(b).unwrap();
            }
            let out = e.finish().unwrap();
            let ct = t.elapsed();
            let t = Instant::now();
            let mut d = zstd::Decoder::new(&out[..]).unwrap();
            d.window_log_max(27).unwrap();
            let mut b = vec![0u8; 1 << 20];
            while d.read(&mut b).unwrap() > 0 {}
            println!(
                "  pack l{lvl} w{w}: {} KB {:.2}% compress {:.1}s decompress {:.2}s",
                out.len() >> 10,
                100.0 * out.len() as f64 / total as f64,
                ct.as_secs_f64(),
                t.elapsed().as_secs_f64()
            );
        }
    }
}
