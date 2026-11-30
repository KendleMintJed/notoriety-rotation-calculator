use calculator::{
    RealTimeDurations, Rotation,
    bonuses::GeneralMultipliers,
    presets::{HeistPreset, PresetStore, StrategyPreset},
};

use good_lp::{Solution, SolverModel, constraint, default_solver, variable, variables};

fn rotation_combinations(
    mut rotation: Rotation,
    choises: &[(HeistPreset, StrategyPreset)],
    multipliers: &GeneralMultipliers,
) -> Vec<Rotation> {
    let mut rotations = vec![];
    loop {
        let level = rotation.final_level(multipliers);

        if level.get_level() == 100 {
            break;
        }

        if choises.len() > 1
            && level.get_skill_points() + multipliers.skill_perks.get_bonus()
                >= choises[1].1.min_skills
        {
            rotations.append(&mut rotation_combinations(
                rotation.clone(),
                &choises[1..],
                multipliers,
            ));
        }
        rotation.0.push(choises[0].clone());
    }

    rotations.push(rotation);
    rotations
}

fn find_best_rotation(
    mut choises: Vec<(HeistPreset, StrategyPreset)>,
    multipliers: &GeneralMultipliers,
    durations: &RealTimeDurations,
) {
    choises.sort_by_key(|x| x.1.min_skills);
    let rotations = rotation_combinations(Rotation(Vec::new()), choises.as_slice(), &multipliers);
    let mut values = rotations
        .iter()
        .map(|rotation| {
            let events = rotation.calculate(multipliers, durations);
            let (cum_cash, cum_rta) = if let Some(last) = events.last() {
                (last.cum_rewards.cash, last.cum_real_time)
            } else {
                (0, 0.0)
            };
            (rotation, cum_cash, cum_rta)
        })
        .collect::<Vec<_>>();
    values.sort_by(|a, b| {
        let a = a.1 as f32 / a.2;
        let b = b.1 as f32 / b.2;
        if a == b {
            std::cmp::Ordering::Equal
        } else if a < b {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Less
        }
    });
    let mut time = f32::MAX;
    let values = values
        .iter()
        .filter(|(_, _, cum_rta)| {
            if *cum_rta < time {
                time = *cum_rta;
                true
            } else {
                false
            }
        })
        .map(|(rot, cum_cash, cum_rta)| {
            format!(
                "{} / {} = {}: {}",
                cum_cash,
                display_time(*cum_rta),
                *cum_cash as f32 / cum_rta,
                display_rotation(rot)
            )
        })
        .collect::<Vec<_>>();

    for value in values {
        println!("{}", value);
    }
}

fn display_time(time: f32) -> String {
    format!("{}:{:0>2}", (time / 60.0) as u32, (time % 60.0).round())
}

fn display_rotation(rotation: &Rotation) -> String {
    format!(
        "{:?}",
        rotation
            .0
            .iter()
            .fold(
                Vec::new(),
                |mut acc: Vec<(u32, u32, String, i32)>, (heist_preset, strategy_preset)| {
                    if let Some((i, _)) = acc
                        .iter()
                        .enumerate()
                        .filter(|(i, v)| v.0 == heist_preset.id && v.1 == strategy_preset.id)
                        .next()
                    {
                        acc[i].3 += 1;
                    } else {
                        acc.push((
                            heist_preset.id,
                            strategy_preset.id,
                            format!(
                                "{} {} {}p ({}pts)",
                                heist_preset.name,
                                strategy_preset.name,
                                strategy_preset.strategy.crew.get_players(),
                                strategy_preset.min_skills
                            ),
                            1,
                        ));
                    }
                    acc
                },
            )
            .into_iter()
            .map(|x| format!("{} x{}", x.2, x.3))
            .collect::<Vec<_>>()
    )
}

fn print_best_rotations() {
    let store = PresetStore::generate_default_presets();
    let data = store.get_data();

    let heists = vec![
        // Nigthclub
        (data[0].0.clone(), data[0].1[0].clone()), // fs full skills
        (data[0].0.clone(), data[0].1[1].clone()), // fs lvl1 skills
        (data[0].0.clone(), data[0].1[2].clone()), // min full skills
        (data[0].0.clone(), data[0].1[3].clone()), // min lvl1 skills
        // Shadow Raid
        (data[1].0.clone(), data[1].1[0].clone()), // full skills
        (data[1].0.clone(), data[1].1[1].clone()), // lvl1 skills
        // Depot
        (data[2].0.clone(), data[2].1[0].clone()), // fs
        (data[2].0.clone(), data[2].1[1].clone()), // min
        // Rush Hour
        (data[3].0.clone(), data[3].1[0].clone()),
        // Diamond Store
        (data[4].0.clone(), data[4].1[0].clone()), // min
        (data[4].0.clone(), data[4].1[1].clone()), // fs
        // Art Gallery
        (data[5].0.clone(), data[5].1[0].clone()),
    ];

    let mut multipliers = GeneralMultipliers::default();
    //multipliers.xp_gamepass = true;
    //multipliers.xp_boost = true;
    //multipliers.cash_gamepass = true;
    //multipliers.cash_boost = true;

    find_best_rotation(heists, &multipliers, &RealTimeDurations::default());
}

mod gp_and_boost;
use gp_and_boost::gp_and_boost;
mod gp_or_boost;
use gp_or_boost::gp_or_boost;
mod no_gp_no_boost;
use no_gp_no_boost::no_gp_no_boost;

struct Item {
    pub cash: u32,
    pub time: f32,
    pub name: String,
}

fn main() {
    let store = PresetStore::generate_default_presets();
    let data = store.get_data();
    let (multipliers, rotations_i) = no_gp_no_boost();
    let durations = RealTimeDurations::default();

    let mut rotations = vec![];
    for rotation_i in rotations_i {
        let mut rotation = vec![];
        for (heist_i, strategy_i, count) in rotation_i {
            let heist = data[heist_i].0.clone();
            let strategy = data[heist_i].1[strategy_i].clone();
            for _ in 0..count {
                rotation.push((heist.clone(), strategy.clone()));
            }
        }
        rotations.push(Rotation(rotation));
    }

    let items = rotations
        .iter()
        .map(|rot| {
            let data = rot.calculate(&multipliers, &durations).last().unwrap();
            Item {
                cash: data.cum_rewards.cash,
                time: data.cum_real_time,
                name: display_rotation(rot),
            }
        })
        .collect::<Vec<_>>();

    let mut vars = variables!();

    let x = items
        .iter()
        .map(|_| vars.add(variable().integer().min(0)))
        .collect::<Vec<_>>();

    let total_time: good_lp::Expression = items
        .iter()
        .zip(&x)
        .map(|(item, &amount)| item.time as f64 * amount)
        .sum();

    let total_cost: good_lp::Expression = items
        .iter()
        .zip(&x)
        .map(|(item, &amount)| item.cash as f64 * amount)
        .sum();

    let solution = vars
        .minimise(total_time.clone())
        .using(default_solver)
        .with(constraint!(
            x.iter().copied().sum::<good_lp::Expression>() == 225
        ))
        .with(constraint!(total_cost >= 62_500_000.0 * 225.0))
        .solve()
        .unwrap();

    for (j, amount) in x.iter().enumerate() {
        println!("{}x {}", solution.value(*amount), items[j].name);
    }
    println!(
        "minimum total time: {}",
        display_time(solution.eval(total_time) as f32)
    );
}
