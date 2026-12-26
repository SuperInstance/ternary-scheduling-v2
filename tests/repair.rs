//! Regression tests, and random comparisons with a plain model.
use ternary_scheduling_v2::*;

fn rnd(seed: &mut u64, n: u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed % n
}
const NAMES: [&str; 3] = ["cpu", "gpu", "none"];

#[test]
fn a_blocked_job_holds_nothing() {
    let mut s = JobScheduler::new();
    s.add_pool("cpu", 8);
    s.add_pool("gpu", 1);
    let job = |id| {
        Job::new(id, Priority::Normal, 0)
            .require_resource("cpu", 1)
            .require_resource("gpu", 1)
    };
    s.submit_job(job(1));
    s.submit_job(job(2));
    assert_eq!(s.schedule_next().unwrap().id, 1);
    // HashMap order varies, so try often.
    for _ in 0..50 {
        assert!(s.schedule_next().is_none());
    }
    assert_eq!(s.pools["cpu"].allocated, 1);
}

#[test]
fn random_runs_match_a_plain_model() {
    let mut seed = 0x5bd1_e995_9e37_79b9u64;
    for case in 0..2000 {
        let mut s = JobScheduler::new();
        let caps = [rnd(&mut seed, 4) as u32, rnd(&mut seed, 4) as u32];
        s.add_pool("cpu", caps[0]);
        s.add_pool("gpu", caps[1]);
        // The model: a queue per priority of (id, needs), and what is running.
        let (mut high, mut normal) = (Vec::new(), Vec::new());
        let mut running: Vec<(Job, [u32; 3])> = Vec::new();
        let mut rejected = Vec::new();
        for id in 1..40u64 {
            match rnd(&mut seed, 3) {
                0 => {
                    let mut need = [0u32; 3];
                    let priority =
                        [Priority::Normal, Priority::Priority][rnd(&mut seed, 2) as usize];
                    let mut job = Job::new(id, priority, 0);
                    for (i, n) in need.iter_mut().enumerate() {
                        if rnd(&mut seed, if i == 2 { 8 } else { 2 }) == 0 {
                            *n = 1 + rnd(&mut seed, 3) as u32;
                            job = job.require_resource(NAMES[i], *n);
                        }
                    }
                    s.submit_job(job);
                    let q = if priority == Priority::Priority {
                        &mut high
                    } else {
                        &mut normal
                    };
                    q.push((id, need));
                }
                1 => {
                    let mut want = None;
                    loop {
                        let q = if high.is_empty() {
                            &mut normal
                        } else {
                            &mut high
                        };
                        let Some(&(jid, need)) = q.first() else { break };
                        if need[2] > 0 || need[0] > caps[0] || need[1] > caps[1] {
                            rejected.push(jid);
                            q.remove(0);
                            continue;
                        }
                        let used = |i: usize| running.iter().map(|r| r.1[i]).sum::<u32>();
                        if used(0) + need[0] <= caps[0] && used(1) + need[1] <= caps[1] {
                            want = Some((jid, need));
                            q.remove(0);
                        }
                        break;
                    }
                    let got = s.schedule_next();
                    assert_eq!(got.as_ref().map(|j| j.id), want.map(|w| w.0), "case {case}");
                    if let (Some(j), Some((_, need))) = (got, want) {
                        running.push((j, need));
                    }
                }
                _ => {
                    if !running.is_empty() {
                        let i = rnd(&mut seed, running.len() as u64) as usize;
                        s.complete(running.remove(i).0);
                    }
                }
            }
            for (i, name) in NAMES[..2].iter().enumerate() {
                let used: u32 = running.iter().map(|r| r.1[i]).sum();
                assert_eq!(s.pools[*name].allocated, used, "case {case}");
            }
            assert_eq!(s.rejected, rejected, "case {case}");
        }
    }
}

#[test]
fn the_least_loaded_worker_is_chosen() {
    let mut seed = 0x0123_4567_89ab_cdefu64;
    for case in 0..2000 {
        let mut lb = LoadBalancer::new();
        let mut all = Vec::new();
        for id in 0..1 + rnd(&mut seed, 6) {
            let mut w = WorkerState::new(id, rnd(&mut seed, 11) as usize);
            w.job_count = rnd(&mut seed, 11) as usize;
            all.push((w.job_count, w.capacity, id));
            lb.add_worker(w);
        }
        // Up to 80% and not full; lowest share of capacity, then lowest id.
        all.retain(|&(j, c, _)| j < c && 5 * j <= 4 * c);
        all.sort_by(|a, b| (a.0 * b.1).cmp(&(b.0 * a.1)).then(a.2.cmp(&b.2)));
        assert_eq!(lb.select_worker(), all.first().map(|w| w.2), "case {case}");
    }
}

#[test]
fn completing_a_job_that_never_started_releases_nothing() {
    let mut s = JobScheduler::new();
    s.add_pool("cpu", 2);
    s.submit_job(Job::new(1, Priority::Normal, 0).require_resource("cpu", 2));
    s.schedule_next().unwrap();
    s.complete(Job::new(9, Priority::Normal, 0).require_resource("cpu", 2));
    assert_eq!(s.pools["cpu"].allocated, 2);
}

#[test]
fn time_saturates_and_the_deadline_tick_is_at_risk() {
    let mut s = JobScheduler::new();
    s.advance_time(u64::MAX);
    s.advance_time(1);
    let mut t = DeadlineTracker::new();
    t.advance(5);
    let jobs = [Job::new(1, Priority::Normal, 0).with_deadline(5)];
    assert_eq!(t.at_risk_jobs(&jobs, 0), [1]);
    t.advance(u64::MAX);
}

#[test]
fn an_inversion_is_reported_once() {
    let need = |id, p| {
        Job::new(id, p, 0)
            .require_resource("cpu", 1)
            .require_resource("gpu", 1)
    };
    let pools = [ResourcePool::new("cpu", 0), ResourcePool::new("gpu", 0)];
    let got = PriorityInversionDetector::new().detect(
        &[need(1, Priority::Normal)],
        &[need(2, Priority::Priority)],
        &pools,
    );
    assert_eq!(got, [(2, 1)]);
}
