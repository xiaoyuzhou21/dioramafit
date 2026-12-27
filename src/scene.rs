//! Deterministic procedural scene generation.
//!
//! Everything here is integer arithmetic: a splitmix64 stream plus an
//! integer value-noise field. The same seed/theme/size therefore produces
//! byte-identical output on every platform, with no floating-point drift.
//!
//! Internal coordinates: `x` east, `y` north, `z` up. The GLB writer bakes
//! the axis conversion to glTF's Y-up right-handed system; the preview
//! renderer projects this space isometrically.

/// Algorithm version recorded in the GLB `asset.extras` and the manifest.
/// Bump when generation changes so old seeds are recognisably different.
pub const ALGO_VERSION: u32 = 1;

pub const MIN_SIZE: u32 = 7;
pub const MAX_SIZE: u32 = 21;
pub const DEFAULT_SIZE: u32 = 11;
pub const DEFAULT_SEED: u64 = 42;
pub const DEFAULT_THEME: &str = "harbor-night";

/// An sRGB colour, one byte per channel, written literally in the palettes.
pub type Rgb = [u8; 3];

const fn rgb(hex: u32) -> Rgb {
    [
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
    ]
}

/// One axis-aligned box in internal coordinates (x east, y north, z up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box3 {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub color: Rgb,
}

impl Box3 {
    pub fn new(min: [f32; 3], max: [f32; 3], color: Rgb) -> Self {
        debug_assert!(min[0] < max[0] && min[1] < max[1] && min[2] < max[2]);
        Box3 { min, max, color }
    }

    /// Box from centre-x/y, footprint, and z range.
    fn centred(cx: f32, cy: f32, w: f32, d: f32, z0: f32, z1: f32, color: Rgb) -> Self {
        Box3::new(
            [cx - w / 2.0, cy - d / 2.0, z0],
            [cx + w / 2.0, cy + d / 2.0, z1],
            color,
        )
    }
}

/// Baked three-face shading multipliers (top, +x face, +y face).
/// Applied in sRGB space for the preview, then converted to linear for
/// GLB `COLOR_0`, so both outputs agree.
pub const FACE_SHADE: [f32; 3] = [1.0, 0.78, 0.60];

pub fn shade(color: Rgb, face: usize) -> Rgb {
    let m = FACE_SHADE[face];
    [
        (f32::from(color[0]) * m).round() as u8,
        (f32::from(color[1]) * m).round() as u8,
        (f32::from(color[2]) * m).round() as u8,
    ]
}

/// A literal-RGB palette plus the small behavioural switches that make a
/// theme read differently (roof style, tree style, landmark).
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub name: &'static str,
    pub description: &'static str,
    pub description_zh: &'static str,
    pub bg: Rgb,
    pub bg_decor: Rgb,
    pub water: Rgb,
    pub water_alt: Rgb,
    pub shore: Rgb,
    pub ground: Rgb,
    pub ground_alt: Rgb,
    pub cliff: Rgb,
    pub plinth: Rgb,
    pub trunk: Rgb,
    pub leaf: Rgb,
    pub leaf_alt: Rgb,
    pub rock: Rgb,
    pub walls: [Rgb; 3],
    pub roofs: [Rgb; 3],
    pub window: Rgb,
    pub door: Rgb,
    pub accent: Rgb,
    pub accent_alt: Rgb,
    pub dock: Rgb,
    pub roof_style: RoofStyle,
    pub tree_style: TreeStyle,
    pub landmark: Landmark,
    /// Probability (per mille) that a free grass cell gets a tree.
    pub tree_density: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoofStyle {
    Gable,
    Flat,
    SnowGable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeStyle {
    Round,
    Pine,
    Cactus,
    SnowPine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landmark {
    Lighthouse,
    GreatTree,
    Well,
    Snowman,
}

pub const THEMES: [Theme; 5] = [
    Theme {
        name: "harbor-night",
        description: "Moonlit harbour island: lighthouse, dock, warm lit windows",
        description_zh: "月光下的港湾小岛：灯塔、码头、暖黄亮窗",
        bg: rgb(0x0b1026),
        bg_decor: rgb(0xf4ead0),
        water: rgb(0x14365e),
        water_alt: rgb(0x1d4a7a),
        shore: rgb(0xc2a878),
        ground: rgb(0x2e6b4f),
        ground_alt: rgb(0x26593f),
        cliff: rgb(0x5a4632),
        plinth: rgb(0x2c2118),
        trunk: rgb(0x4a3220),
        leaf: rgb(0x1f5c46),
        leaf_alt: rgb(0x2a7a58),
        rock: rgb(0x6b7280),
        walls: [rgb(0xe8dcc3), rgb(0xd9b48f), rgb(0xb8c4ce)],
        roofs: [rgb(0x8a3b34), rgb(0x374f6b), rgb(0x6b4a2f)],
        window: rgb(0xffd76a),
        door: rgb(0x4a3220),
        accent: rgb(0xc0392b),
        accent_alt: rgb(0xf2ede0),
        dock: rgb(0x7a5a38),
        roof_style: RoofStyle::Gable,
        tree_style: TreeStyle::Pine,
        landmark: Landmark::Lighthouse,
        tree_density: 300,
    },
    Theme {
        name: "forest-day",
        description: "Sunny forest village with a great tree and flower meadows",
        description_zh: "阳光下的森林村庄：大树与繁花草甸",
        bg: rgb(0xbfe3f2),
        bg_decor: rgb(0xffdf6b),
        water: rgb(0x3a9ad9),
        water_alt: rgb(0x63b8e8),
        shore: rgb(0xecd9a0),
        ground: rgb(0x5cb85c),
        ground_alt: rgb(0x4aa84e),
        cliff: rgb(0x8a6a48),
        plinth: rgb(0x5d4630),
        trunk: rgb(0x7a5230),
        leaf: rgb(0x2e8b47),
        leaf_alt: rgb(0x57b25e),
        rock: rgb(0x9aa0a6),
        walls: [rgb(0xf6ead2), rgb(0xf0d9b5), rgb(0xe3cfa8)],
        roofs: [rgb(0xc65a3a), rgb(0xa8482e), rgb(0x7a8b4a)],
        window: rgb(0xffe9a8),
        door: rgb(0x6b4423),
        accent: rgb(0xe86a92),
        accent_alt: rgb(0xffd166),
        dock: rgb(0xa87c50),
        roof_style: RoofStyle::Gable,
        tree_style: TreeStyle::Round,
        landmark: Landmark::GreatTree,
        tree_density: 430,
    },
    Theme {
        name: "desert",
        description: "Adobe oasis town: flat roofs, cacti, a stone well",
        description_zh: "土坯绿洲小镇：平顶屋、仙人掌、石井",
        bg: rgb(0xf7d9a8),
        bg_decor: rgb(0xffb84d),
        water: rgb(0x2fb3a6),
        water_alt: rgb(0x5cc9bc),
        shore: rgb(0xe8c078),
        ground: rgb(0xdfb96e),
        ground_alt: rgb(0xd2a95c),
        cliff: rgb(0xb07a4f),
        plinth: rgb(0x7a5230),
        trunk: rgb(0x3d9970),
        leaf: rgb(0x3d9970),
        leaf_alt: rgb(0x57b25e),
        rock: rgb(0xb07a4f),
        walls: [rgb(0xe6c39a), rgb(0xdcb183), rgb(0xf0d3ab)],
        roofs: [rgb(0xa9713f), rgb(0x96622f), rgb(0xb9834a)],
        window: rgb(0x5a3a22),
        door: rgb(0x5a3a22),
        accent: rgb(0xc0392b),
        accent_alt: rgb(0x2fb3a6),
        dock: rgb(0xa87c50),
        roof_style: RoofStyle::Flat,
        tree_style: TreeStyle::Cactus,
        landmark: Landmark::Well,
        tree_density: 320,
    },
    Theme {
        name: "snow",
        description: "Snowy pine village: snow-capped roofs, frozen shore, a snowman",
        description_zh: "雪原松林村庄：积雪屋顶、冰封岸线、雪人",
        bg: rgb(0xdfeaf5),
        bg_decor: rgb(0xffffff),
        water: rgb(0x9fd0e8),
        water_alt: rgb(0xc2e2f2),
        shore: rgb(0xeef4f8),
        ground: rgb(0xf4f8fb),
        ground_alt: rgb(0xe2ecf4),
        cliff: rgb(0x7a8a99),
        plinth: rgb(0x4a3a2c),
        trunk: rgb(0x5d4630),
        leaf: rgb(0x2c5f4a),
        leaf_alt: rgb(0x3a7a5c),
        rock: rgb(0x8a97a5),
        walls: [rgb(0xc98a5a), rgb(0xb87a4e), rgb(0xdba06e)],
        roofs: [rgb(0x7a3b2e), rgb(0x5d4a6b), rgb(0x8a4a34)],
        window: rgb(0xffd76a),
        door: rgb(0x4a3220),
        accent: rgb(0xc0392b),
        accent_alt: rgb(0xf4f8fb),
        dock: rgb(0x7a5a38),
        roof_style: RoofStyle::SnowGable,
        tree_style: TreeStyle::SnowPine,
        landmark: Landmark::Snowman,
        tree_density: 340,
    },
    Theme {
        name: "autumn",
        description: "Maple-red autumn village: golden meadows, a great maple, low sun",
        description_zh: "枫红秋日村庄：金色草甸、大枫树、低阳",
        bg: rgb(0xf6dfc0),
        bg_decor: rgb(0xff9e57),
        water: rgb(0x2e7d9b),
        water_alt: rgb(0x4da3b8),
        shore: rgb(0xe8c88f),
        ground: rgb(0xc9a24b),
        ground_alt: rgb(0xb98a3e),
        cliff: rgb(0x7a5233),
        plinth: rgb(0x4a3220),
        trunk: rgb(0x5d3a22),
        leaf: rgb(0xd95f33),
        leaf_alt: rgb(0xe88f3a),
        rock: rgb(0x8a7a68),
        walls: [rgb(0xf6ead2), rgb(0xeed9b8), rgb(0xe3c39a)],
        roofs: [rgb(0x8a3b2e), rgb(0x6b4423), rgb(0xa8482e)],
        window: rgb(0xffd76a),
        door: rgb(0x5a3a22),
        accent: rgb(0xc0392b),
        accent_alt: rgb(0xf2c14e),
        dock: rgb(0xa87c50),
        roof_style: RoofStyle::Gable,
        tree_style: TreeStyle::Round,
        landmark: Landmark::GreatTree,
        tree_density: 400,
    },
];

pub fn theme_by_name(name: &str) -> Option<&'static Theme> {
    THEMES.iter().find(|t| t.name == name)
}

pub fn theme_names() -> Vec<&'static str> {
    THEMES.iter().map(|t| t.name).collect()
}

/// splitmix64: tiny, fast, fully deterministic across platforms.
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        mix64(self.state)
    }

    /// Uniform-ish value in `0..n` (n > 0). Modulo bias is irrelevant here.
    pub fn below(&mut self, n: u32) -> u32 {
        (self.next_u64() % u64::from(n)) as u32
    }

    /// True with probability `per_mille / 1000`.
    pub fn chance(&mut self, per_mille: u32) -> bool {
        self.below(1000) < per_mille
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u32) as usize]
    }
}

pub fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Hash of (seed, a, b) to a byte, for value noise and per-cell decisions
/// that must not depend on visitation order.
fn hash_byte(seed: u64, a: i64, b: i64) -> u32 {
    let h = mix64(
        seed ^ (a as u64).wrapping_mul(0xa24b_aed4_963e_e407)
            ^ (b as u64).wrapping_mul(0x9fb2_1c65_1e98_df25),
    );
    (h >> 56) as u32
}

/// Integer value noise with a lattice spacing of 3 cells, bilinearly
/// interpolated. Returns 0..=255.
fn value_noise(seed: u64, i: i64, j: i64) -> i64 {
    const SPACING: i64 = 3;
    let li = i.div_euclid(SPACING);
    let lj = j.div_euclid(SPACING);
    let fi = i.rem_euclid(SPACING); // 0..2
    let fj = j.rem_euclid(SPACING);
    let v00 = i64::from(hash_byte(seed, li, lj));
    let v10 = i64::from(hash_byte(seed, li + 1, lj));
    let v01 = i64::from(hash_byte(seed, li, lj + 1));
    let v11 = i64::from(hash_byte(seed, li + 1, lj + 1));
    // Smoothstep weights in fixed point (denominator SPACING^2 = 9 steps of
    // the classic 3t^2-2t^3 evaluated on thirds: 0, 7/27, 20/27, 1).
    let w = [0i64, 7, 20, 27];
    let wi = w[fi as usize];
    let wj = w[fj as usize];
    let top = v00 * (27 - wi) + v10 * wi;
    let bottom = v01 * (27 - wi) + v11 * wi;
    (top * (27 - wj) + bottom * wj) / (27 * 27)
}

/// A generated scene: the boxes plus the facts the manifest reports.
#[derive(Clone, Debug)]
pub struct Scene {
    pub seed: u64,
    pub theme: &'static Theme,
    pub size: u32,
    pub boxes: Vec<Box3>,
    pub houses: u32,
    pub trees: u32,
}

impl Scene {
    pub fn triangles(&self) -> u64 {
        self.boxes.len() as u64 * 12
    }

    /// Distinct shaded colours across all box faces (what the preview
    /// palette and GLB vertex colours draw from, before background).
    pub fn shaded_color_count(&self) -> usize {
        let mut seen: Vec<Rgb> = Vec::new();
        for b in &self.boxes {
            for face in 0..3 {
                let c = shade(b.color, face);
                if !seen.contains(&c) {
                    seen.push(c);
                }
            }
        }
        seen.len()
    }
}

/// Cell centre coordinate for grid index `i` in an `n`-wide island.
fn cell_centre(i: u32, n: u32) -> f32 {
    i as f32 - (n as f32 - 1.0) / 2.0
}

/// Terrain height in half-units: `hu <= 0` is under water, 1 is shore,
/// 2+ is buildable ground. Water surface sits at z = 0.
fn terrain_heights(seed: u64, n: u32) -> Vec<i32> {
    let ni = n as i64;
    let mut heights = vec![0i32; (n * n) as usize];
    for j in 0..n {
        for i in 0..n {
            // Doubled offsets from centre keep everything integral.
            let dx = 2 * i as i64 - (ni - 1);
            let dz = 2 * j as i64 - (ni - 1);
            let r2 = dx * dx + dz * dz;
            let max_r2 = (ni - 1) * (ni - 1); // edge midpoint
            let fall = 255 - (r2 * 255 / max_r2).min(255);
            let noise = value_noise(seed ^ 0x51ab_3c9d_77e0_1234, i as i64, j as i64);
            let score = fall + noise / 2 - 88;
            let mut hu = (score / 42).clamp(-2, 6) as i32;
            // Guarantee a village plateau at the centre for every seed.
            let chebyshev = dx.abs().max(dz.abs());
            if chebyshev <= 1 {
                hu = hu.max(3);
            } else if chebyshev <= 3 && n >= 9 {
                hu = hu.max(2);
            }
            heights[(j * n + i) as usize] = hu;
        }
    }
    heights
}

pub fn generate(seed: u64, theme: &'static Theme, size: u32) -> Scene {
    let n = size;
    let heights = terrain_heights(seed, n);
    let height_at = |i: u32, j: u32| heights[(j * n + i) as usize];
    let mut rng = Rng::new(seed ^ 0xd10a_4a11_5eed_0001 ^ (u64::from(n) << 32));
    let mut boxes: Vec<Box3> = Vec::new();

    // --- Plinth and water -------------------------------------------------
    boxes.push(Box3::centred(
        0.0,
        0.0,
        n as f32 + 2.8,
        n as f32 + 2.8,
        -2.3,
        -1.55,
        theme.plinth,
    ));
    boxes.push(Box3::centred(
        0.0,
        0.0,
        n as f32 + 2.2,
        n as f32 + 2.2,
        -1.55,
        -1.35,
        theme.cliff,
    ));
    boxes.push(Box3::centred(
        0.0,
        0.0,
        n as f32 + 2.2,
        n as f32 + 2.2,
        -1.35,
        0.0,
        theme.water,
    ));

    // --- Terrain columns ----------------------------------------------------
    for j in 0..n {
        for i in 0..n {
            let hu = height_at(i, j);
            let cx = cell_centre(i, n);
            let cy = cell_centre(j, n);
            if hu <= 0 {
                // Sparkle tiles on open water, sparse and order-independent.
                if hash_byte(seed ^ 0x77aa, i as i64, j as i64) < 42 {
                    boxes.push(Box3::centred(
                        cx,
                        cy,
                        0.92,
                        0.92,
                        -0.02,
                        0.03,
                        theme.water_alt,
                    ));
                }
                continue;
            }
            let top = hu as f32 * 0.5;
            boxes.push(Box3::centred(
                cx,
                cy,
                1.0,
                1.0,
                -1.35,
                top - 0.14,
                theme.cliff,
            ));
            let cap = if hu == 1 {
                theme.shore
            } else if hash_byte(seed ^ 0x33cc, i as i64, j as i64) < 96 {
                theme.ground_alt
            } else {
                theme.ground
            };
            boxes.push(Box3::centred(cx, cy, 1.0, 1.0, top - 0.14, top, cap));
        }
    }

    // --- Occupancy grid: one object per land cell, no overlaps -------------
    let mut occupied = vec![false; (n * n) as usize];
    let idx = |i: u32, j: u32| (j * n + i) as usize;

    // Candidate cells in a deterministic shuffled order (hash sort keys).
    let mut candidates: Vec<(u64, u32, u32)> = Vec::new();
    for j in 0..n {
        for i in 0..n {
            if height_at(i, j) >= 2 {
                let key = mix64(seed ^ ((u64::from(j) << 32) | u64::from(i)) ^ 0x0cc0_ffee);
                candidates.push((key, i, j));
            }
        }
    }
    candidates.sort_unstable();

    // --- Landmark first so it always gets a good cell ----------------------
    place_landmark(theme, seed, n, &heights, &mut occupied, &mut boxes);

    // --- Houses -------------------------------------------------------------
    let house_target = (n * 9 / 10).clamp(4, 14);
    let mut houses = 0u32;
    // Two passes: first keep one cell of breathing room between houses,
    // then relax so small islands still get a village.
    for pass in 0..2 {
        for &(_, i, j) in &candidates {
            if houses >= house_target {
                break;
            }
            if occupied[idx(i, j)] {
                continue;
            }
            if pass == 0 && house_neighbour(&occupied, n, i, j) {
                continue;
            }
            // Prefer flatter ground in pass 0.
            if pass == 0 && local_slope(&heights, n, i, j) > 2 {
                continue;
            }
            occupied[idx(i, j)] = true;
            let top = height_at(i, j) as f32 * 0.5;
            build_house(
                theme,
                &mut rng,
                cell_centre(i, n),
                cell_centre(j, n),
                top,
                &mut boxes,
            );
            houses += 1;
        }
    }

    // --- Trees, rocks, details on the remaining cells ----------------------
    let mut trees = 0u32;
    for &(_, i, j) in &candidates {
        if occupied[idx(i, j)] {
            continue;
        }
        let top = height_at(i, j) as f32 * 0.5;
        let cx = cell_centre(i, n);
        let cy = cell_centre(j, n);
        let roll = rng.below(1000);
        if roll < theme.tree_density {
            occupied[idx(i, j)] = true;
            build_tree(theme, &mut rng, cx, cy, top, &mut boxes);
            trees += 1;
        } else if roll < theme.tree_density + 70 {
            occupied[idx(i, j)] = true;
            build_rock(theme, &mut rng, cx, cy, top, &mut boxes);
        } else if roll < theme.tree_density + 150 && matches!(theme.name, "forest-day" | "autumn") {
            occupied[idx(i, j)] = true;
            build_flowers(theme, &mut rng, cx, cy, top, &mut boxes);
        } else if roll < theme.tree_density + 120 && theme.name == "harbor-night" {
            occupied[idx(i, j)] = true;
            build_lamp(theme, cx, cy, top, &mut boxes);
        }
    }

    // Rocks also on the shore line.
    for j in 0..n {
        for i in 0..n {
            if height_at(i, j) == 1
                && !occupied[idx(i, j)]
                && hash_byte(seed ^ 0x51f0, i as i64, j as i64) < 36
            {
                occupied[idx(i, j)] = true;
                build_rock(
                    theme,
                    &mut rng,
                    cell_centre(i, n),
                    cell_centre(j, n),
                    0.5,
                    &mut boxes,
                );
            }
        }
    }

    // --- Harbor dock: planks out over the water from a shore cell ----------
    if theme.landmark == Landmark::Lighthouse {
        build_dock(theme, seed, n, &heights, &mut boxes);
    }

    Scene {
        seed,
        theme,
        size,
        boxes,
        houses,
        trees,
    }
}

/// True if any orthogonal neighbour cell is occupied. Used only as a soft
/// spacing preference for houses in pass 0.
fn house_neighbour(occupied: &[bool], n: u32, i: u32, j: u32) -> bool {
    let at = |i: i64, j: i64| -> bool {
        if i < 0 || j < 0 || i >= i64::from(n) || j >= i64::from(n) {
            false
        } else {
            occupied[(j as u32 * n + i as u32) as usize]
        }
    };
    let (i, j) = (i64::from(i), i64::from(j));
    at(i - 1, j) || at(i + 1, j) || at(i, j - 1) || at(i, j + 1)
}

fn local_slope(heights: &[i32], n: u32, i: u32, j: u32) -> i32 {
    let h = heights[(j * n + i) as usize];
    let mut worst = 0;
    for (di, dj) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
        let (ni, nj) = (i64::from(i) + di, i64::from(j) + dj);
        if ni >= 0 && nj >= 0 && ni < i64::from(n) && nj < i64::from(n) {
            let other = heights[(nj as u32 * n + ni as u32) as usize];
            worst = worst.max((h - other).abs());
        }
    }
    worst
}

fn build_house(theme: &Theme, rng: &mut Rng, cx: f32, cy: f32, ground: f32, boxes: &mut Vec<Box3>) {
    let wall = *rng.pick(&theme.walls);
    let roof = *rng.pick(&theme.roofs);
    let w = 0.68 + rng.below(3) as f32 * 0.06; // 0.68 / 0.74 / 0.80
    let wall_h = 0.52 + rng.below(3) as f32 * 0.12;
    let jx = (rng.below(3) as f32 - 1.0) * 0.05;
    let jy = (rng.below(3) as f32 - 1.0) * 0.05;
    let (cx, cy) = (cx + jx, cy + jy);
    let rotate = rng.chance(500);

    boxes.push(Box3::centred(cx, cy, w, w, ground, ground + wall_h, wall));
    let roof_base = ground + wall_h;

    match theme.roof_style {
        RoofStyle::Gable | RoofStyle::SnowGable => {
            // Three stepped slabs; the ridge runs along x or y.
            for step in 0..3 {
                let shrink = step as f32 * 0.24;
                let (rw, rd) = if rotate {
                    (w + 0.14 - shrink, w + 0.14)
                } else {
                    (w + 0.14, w + 0.14 - shrink)
                };
                let z0 = roof_base + step as f32 * 0.16;
                let color = if theme.roof_style == RoofStyle::SnowGable && step == 2 {
                    theme.ground
                } else {
                    roof
                };
                boxes.push(Box3::centred(cx, cy, rw, rd, z0, z0 + 0.16, color));
            }
            if rng.chance(450) {
                // Chimney.
                boxes.push(Box3::centred(
                    cx + w * 0.28,
                    cy - w * 0.28,
                    0.14,
                    0.14,
                    roof_base + 0.3,
                    roof_base + 0.62,
                    theme.rock,
                ));
            }
        }
        RoofStyle::Flat => {
            // Adobe parapet plus a small stepped dome.
            boxes.push(Box3::centred(
                cx,
                cy,
                w + 0.1,
                w + 0.1,
                roof_base,
                roof_base + 0.12,
                roof,
            ));
            boxes.push(Box3::centred(
                cx,
                cy,
                w * 0.52,
                w * 0.52,
                roof_base + 0.12,
                roof_base + 0.3,
                roof,
            ));
            boxes.push(Box3::centred(
                cx,
                cy,
                w * 0.3,
                w * 0.3,
                roof_base + 0.3,
                roof_base + 0.44,
                wall,
            ));
        }
    }

    // Door and lit windows on the two camera-facing sides (+x and +y),
    // protruding slightly so they read in both the preview and the GLB.
    let door_z1 = ground + wall_h * 0.72;
    boxes.push(Box3::new(
        [cx + w / 2.0 - 0.01, cy - 0.09, ground],
        [cx + w / 2.0 + 0.03, cy + 0.09, door_z1],
        theme.door,
    ));
    let win_z0 = ground + wall_h * 0.42;
    let win_z1 = ground + wall_h * 0.78;
    boxes.push(Box3::new(
        [cx + w / 2.0 - 0.01, cy + w * 0.22, win_z0],
        [cx + w / 2.0 + 0.03, cy + w * 0.22 + 0.16, win_z1],
        theme.window,
    ));
    boxes.push(Box3::new(
        [cx - w * 0.30, cy + w / 2.0 - 0.01, win_z0],
        [cx - w * 0.30 + 0.16, cy + w / 2.0 + 0.03, win_z1],
        theme.window,
    ));
    if rng.chance(600) {
        boxes.push(Box3::new(
            [cx + w * 0.14, cy + w / 2.0 - 0.01, win_z0],
            [cx + w * 0.14 + 0.16, cy + w / 2.0 + 0.03, win_z1],
            theme.window,
        ));
    }
}

fn build_tree(theme: &Theme, rng: &mut Rng, cx: f32, cy: f32, ground: f32, boxes: &mut Vec<Box3>) {
    let leaf = if rng.chance(500) {
        theme.leaf
    } else {
        theme.leaf_alt
    };
    let s = 0.85 + rng.below(3) as f32 * 0.15;
    match theme.tree_style {
        TreeStyle::Round => {
            boxes.push(Box3::centred(
                cx,
                cy,
                0.14,
                0.14,
                ground,
                ground + 0.34 * s,
                theme.trunk,
            ));
            boxes.push(Box3::centred(
                cx,
                cy,
                0.62 * s,
                0.62 * s,
                ground + 0.3 * s,
                ground + 0.82 * s,
                leaf,
            ));
            boxes.push(Box3::centred(
                cx,
                cy,
                0.42 * s,
                0.42 * s,
                ground + 0.82 * s,
                ground + 1.12 * s,
                leaf,
            ));
        }
        TreeStyle::Pine | TreeStyle::SnowPine => {
            boxes.push(Box3::centred(
                cx,
                cy,
                0.13,
                0.13,
                ground,
                ground + 0.26 * s,
                theme.trunk,
            ));
            let tiers = [(0.66, 0.22, 0.58), (0.5, 0.56, 0.92), (0.34, 0.9, 1.26)];
            for (idx, (w, z0, z1)) in tiers.iter().enumerate() {
                let color = if theme.tree_style == TreeStyle::SnowPine && idx == 2 {
                    theme.ground
                } else {
                    leaf
                };
                boxes.push(Box3::centred(
                    cx,
                    cy,
                    w * s,
                    w * s,
                    ground + z0 * s,
                    ground + z1 * s,
                    color,
                ));
            }
        }
        TreeStyle::Cactus => {
            let green = theme.leaf;
            boxes.push(Box3::centred(
                cx,
                cy,
                0.26,
                0.26,
                ground,
                ground + 0.95 * s,
                green,
            ));
            boxes.push(Box3::centred(
                cx + 0.24,
                cy,
                0.16,
                0.16,
                ground + 0.42 * s,
                ground + 0.78 * s,
                green,
            ));
            boxes.push(Box3::centred(
                cx + 0.13,
                cy,
                0.3,
                0.16,
                ground + 0.42 * s,
                ground + 0.56 * s,
                green,
            ));
            if rng.chance(600) {
                boxes.push(Box3::centred(
                    cx - 0.24,
                    cy,
                    0.16,
                    0.16,
                    ground + 0.55 * s,
                    ground + 0.88 * s,
                    green,
                ));
                boxes.push(Box3::centred(
                    cx - 0.13,
                    cy,
                    0.3,
                    0.16,
                    ground + 0.55 * s,
                    ground + 0.69 * s,
                    green,
                ));
            }
            boxes.push(Box3::centred(
                cx,
                cy,
                0.14,
                0.14,
                ground + 0.95 * s,
                ground + 1.06 * s,
                theme.accent,
            ));
        }
    }
}

fn build_rock(theme: &Theme, rng: &mut Rng, cx: f32, cy: f32, ground: f32, boxes: &mut Vec<Box3>) {
    let w = 0.34 + rng.below(3) as f32 * 0.12;
    boxes.push(Box3::centred(
        cx,
        cy,
        w,
        w * 0.85,
        ground,
        ground + w * 0.62,
        theme.rock,
    ));
    if rng.chance(550) {
        boxes.push(Box3::centred(
            cx + w * 0.18,
            cy - w * 0.1,
            w * 0.55,
            w * 0.5,
            ground + w * 0.62,
            ground + w * 0.95,
            theme.rock,
        ));
    }
}

fn build_flowers(
    theme: &Theme,
    rng: &mut Rng,
    cx: f32,
    cy: f32,
    ground: f32,
    boxes: &mut Vec<Box3>,
) {
    for k in 0..4 {
        let dx = ((k % 2) as f32 - 0.5) * 0.44 + (rng.below(3) as f32 - 1.0) * 0.06;
        let dy = ((k / 2) as f32 - 0.5) * 0.44 + (rng.below(3) as f32 - 1.0) * 0.06;
        let color = if k % 2 == 0 {
            theme.accent
        } else {
            theme.accent_alt
        };
        boxes.push(Box3::centred(
            cx + dx,
            cy + dy,
            0.07,
            0.07,
            ground,
            ground + 0.16,
            theme.leaf,
        ));
        boxes.push(Box3::centred(
            cx + dx,
            cy + dy,
            0.15,
            0.15,
            ground + 0.16,
            ground + 0.27,
            color,
        ));
    }
}

fn build_lamp(theme: &Theme, cx: f32, cy: f32, ground: f32, boxes: &mut Vec<Box3>) {
    boxes.push(Box3::centred(
        cx,
        cy,
        0.09,
        0.09,
        ground,
        ground + 0.72,
        theme.door,
    ));
    boxes.push(Box3::centred(
        cx,
        cy,
        0.2,
        0.2,
        ground + 0.72,
        ground + 0.92,
        theme.window,
    ));
    boxes.push(Box3::centred(
        cx,
        cy,
        0.28,
        0.28,
        ground + 0.92,
        ground + 1.0,
        theme.accent,
    ));
}

fn place_landmark(
    theme: &Theme,
    seed: u64,
    n: u32,
    heights: &[i32],
    occupied: &mut [bool],
    boxes: &mut Vec<Box3>,
) {
    let height_at = |i: u32, j: u32| heights[(j * n + i) as usize];
    // Pick the best-scoring cell for the landmark: coastal for the
    // lighthouse, near-centre for the others. Hash breaks ties.
    let mut best: Option<(i64, u32, u32)> = None;
    for j in 0..n {
        for i in 0..n {
            let hu = height_at(i, j);
            let dx = 2 * i as i64 - (n as i64 - 1);
            let dy = 2 * j as i64 - (n as i64 - 1);
            let r2 = dx * dx + dy * dy;
            let jitter = i64::from(hash_byte(seed ^ 0x1a2b, i as i64, j as i64)) / 8;
            let score = match theme.landmark {
                Landmark::Lighthouse => {
                    if hu < 1 {
                        continue;
                    }
                    // Far from centre, on the shore, facing the camera
                    // (+x/+y side preferred so it is not hidden).
                    r2 + (dx + dy) * 2 + jitter - i64::from(hu) * 6
                }
                _ => {
                    if hu < 2 {
                        continue;
                    }
                    -r2 + (dx + dy) * 3 + jitter
                }
            };
            if best.is_none_or(|(s, _, _)| score > s) {
                best = Some((score, i, j));
            }
        }
    }
    let Some((_, i, j)) = best else { return };
    occupied[(j * n + i) as usize] = true;
    let cx = cell_centre(i, n);
    let cy = cell_centre(j, n);
    let ground = (height_at(i, j) as f32 * 0.5).max(0.5);

    match theme.landmark {
        Landmark::Lighthouse => {
            boxes.push(Box3::centred(
                cx,
                cy,
                0.72,
                0.72,
                ground - 0.1,
                ground + 0.18,
                theme.rock,
            ));
            let bands = 5;
            for b in 0..bands {
                let w = 0.52 - b as f32 * 0.045;
                let color = if b % 2 == 0 {
                    theme.accent_alt
                } else {
                    theme.accent
                };
                let z0 = ground + 0.18 + b as f32 * 0.42;
                boxes.push(Box3::centred(cx, cy, w, w, z0, z0 + 0.42, color));
            }
            let top = ground + 0.18 + bands as f32 * 0.42;
            boxes.push(Box3::centred(
                cx,
                cy,
                0.46,
                0.46,
                top,
                top + 0.14,
                theme.door,
            ));
            boxes.push(Box3::centred(
                cx,
                cy,
                0.34,
                0.34,
                top + 0.14,
                top + 0.48,
                theme.window,
            ));
            boxes.push(Box3::centred(
                cx,
                cy,
                0.44,
                0.44,
                top + 0.48,
                top + 0.62,
                theme.accent,
            ));
            boxes.push(Box3::centred(
                cx,
                cy,
                0.26,
                0.26,
                top + 0.62,
                top + 0.78,
                theme.accent,
            ));
        }
        Landmark::GreatTree => {
            boxes.push(Box3::centred(
                cx,
                cy,
                0.3,
                0.3,
                ground,
                ground + 0.9,
                theme.trunk,
            ));
            boxes.push(Box3::centred(
                cx,
                cy,
                1.05,
                1.05,
                ground + 0.85,
                ground + 1.6,
                theme.leaf,
            ));
            boxes.push(Box3::centred(
                cx,
                cy,
                0.78,
                0.78,
                ground + 1.6,
                ground + 2.2,
                theme.leaf_alt,
            ));
            boxes.push(Box3::centred(
                cx,
                cy,
                0.48,
                0.48,
                ground + 2.2,
                ground + 2.65,
                theme.leaf,
            ));
            for k in 0..3 {
                let dx = [0.42, -0.38, 0.1][k];
                let dy = [0.2, 0.4, -0.44][k];
                boxes.push(Box3::centred(
                    cx + dx,
                    cy + dy,
                    0.16,
                    0.16,
                    ground + 1.15 + k as f32 * 0.3,
                    ground + 1.31 + k as f32 * 0.3,
                    theme.accent_alt,
                ));
            }
        }
        Landmark::Well => {
            boxes.push(Box3::centred(
                cx,
                cy,
                0.78,
                0.78,
                ground,
                ground + 0.34,
                theme.rock,
            ));
            boxes.push(Box3::centred(
                cx,
                cy,
                0.56,
                0.56,
                ground + 0.3,
                ground + 0.4,
                theme.water,
            ));
            boxes.push(Box3::centred(
                cx - 0.34,
                cy,
                0.12,
                0.12,
                ground,
                ground + 0.95,
                theme.door,
            ));
            boxes.push(Box3::centred(
                cx + 0.34,
                cy,
                0.12,
                0.12,
                ground,
                ground + 0.95,
                theme.door,
            ));
            boxes.push(Box3::centred(
                cx,
                cy,
                0.95,
                0.7,
                ground + 0.95,
                ground + 1.09,
                theme.roofs[0],
            ));
            boxes.push(Box3::centred(
                cx,
                cy,
                0.6,
                0.46,
                ground + 1.09,
                ground + 1.22,
                theme.roofs[0],
            ));
        }
        Landmark::Snowman => {
            boxes.push(Box3::centred(
                cx,
                cy,
                0.66,
                0.66,
                ground,
                ground + 0.52,
                theme.accent_alt,
            ));
            boxes.push(Box3::centred(
                cx,
                cy,
                0.48,
                0.48,
                ground + 0.52,
                ground + 0.96,
                theme.accent_alt,
            ));
            boxes.push(Box3::centred(
                cx,
                cy,
                0.34,
                0.34,
                ground + 0.96,
                ground + 1.3,
                theme.accent_alt,
            ));
            boxes.push(Box3::centred(
                cx,
                cy,
                0.46,
                0.46,
                ground + 1.3,
                ground + 1.38,
                theme.door,
            ));
            boxes.push(Box3::centred(
                cx,
                cy,
                0.3,
                0.3,
                ground + 1.38,
                ground + 1.62,
                theme.door,
            ));
            // Carrot nose toward the camera corner, scarf, stick arms.
            boxes.push(Box3::new(
                [cx + 0.1, cy + 0.1, ground + 1.08],
                [cx + 0.3, cy + 0.3, ground + 1.2],
                rgb(0xe67e22),
            ));
            boxes.push(Box3::centred(
                cx,
                cy,
                0.52,
                0.52,
                ground + 0.9,
                ground + 1.02,
                theme.accent,
            ));
            boxes.push(Box3::new(
                [cx + 0.2, cy - 0.05, ground + 0.72],
                [cx + 0.62, cy + 0.05, ground + 0.82],
                theme.trunk,
            ));
            boxes.push(Box3::new(
                [cx - 0.05, cy + 0.2, ground + 0.72],
                [cx + 0.05, cy + 0.62, ground + 0.82],
                theme.trunk,
            ));
        }
    }
}

/// Wooden dock: planks and posts reaching from a shore cell out over the
/// water toward the nearest island edge (+x or +y, camera side).
fn build_dock(theme: &Theme, seed: u64, n: u32, heights: &[i32], boxes: &mut Vec<Box3>) {
    let height_at = |i: u32, j: u32| heights[(j * n + i) as usize];
    // Find a shore/land cell on the +x or +y side with water beyond it.
    let mut best: Option<(u64, u32, u32, bool)> = None; // (key, i, j, along_x)
    for j in 0..n {
        for i in 0..n {
            if height_at(i, j) < 1 {
                continue;
            }
            for along_x in [true, false] {
                let (ni, nj) = if along_x { (i + 1, j) } else { (i, j + 1) };
                if ni >= n || nj >= n || height_at(ni, nj) > 0 {
                    continue;
                }
                // Keep the dock head over the water (extent n + 2.2).
                let along = if along_x {
                    cell_centre(i, n)
                } else {
                    cell_centre(j, n)
                };
                if along + 2.72 > (n as f32 + 2.2) / 2.0 {
                    continue;
                }
                let key = mix64(seed ^ ((u64::from(j) << 32) | u64::from(i)) ^ 0xd0cc);
                if best.is_none_or(|(k, _, _, _)| key > k) {
                    best = Some((key, i, j, along_x));
                }
            }
        }
    }
    let Some((_, i, j, along_x)) = best else {
        return;
    };
    let cx = cell_centre(i, n);
    let cy = cell_centre(j, n);
    let (dx, dy) = if along_x { (1.0, 0.0) } else { (0.0, 1.0) };
    for step in 0..3 {
        let px = cx + dx * (0.75 + step as f32 * 0.85);
        let py = cy + dy * (0.75 + step as f32 * 0.85);
        let (w, d) = if along_x { (0.85, 0.62) } else { (0.62, 0.85) };
        boxes.push(Box3::centred(px, py, w, d, 0.18, 0.3, theme.dock));
        // Posts at the outer corners.
        for side in [-1.0f32, 1.0] {
            let (ox, oy) = if along_x {
                (px + 0.32, py + side * 0.24)
            } else {
                (px + side * 0.24, py + 0.32)
            };
            boxes.push(Box3::centred(ox, oy, 0.1, 0.1, -0.5, 0.42, theme.trunk));
        }
    }
    // A crate and a barrel at the dock head.
    let hx = cx + dx * 2.45;
    let hy = cy + dy * 2.45;
    boxes.push(Box3::centred(hx, hy, 0.34, 0.34, 0.3, 0.64, theme.dock));
    boxes.push(Box3::centred(
        hx - dy * 0.05,
        hy - dx * 0.05,
        0.24,
        0.24,
        0.64,
        0.9,
        theme.accent,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_is_deterministic_and_seed_sensitive() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        let mut c = Rng::new(43);
        let seq_a: Vec<u64> = (0..16).map(|_| a.next_u64()).collect();
        let seq_b: Vec<u64> = (0..16).map(|_| b.next_u64()).collect();
        let seq_c: Vec<u64> = (0..16).map(|_| c.next_u64()).collect();
        assert_eq!(seq_a, seq_b);
        assert_ne!(seq_a, seq_c);
    }

    #[test]
    fn every_theme_and_size_generates_a_village() {
        for theme in &THEMES {
            for size in [MIN_SIZE, DEFAULT_SIZE, MAX_SIZE] {
                for seed in [0u64, 1, 42, 999_999] {
                    let scene = generate(seed, theme, size);
                    assert!(scene.houses >= 3, "{} size {size} seed {seed}", theme.name);
                    assert!(scene.boxes.len() > 100);
                    assert!(scene.shaded_color_count() <= 200);
                    for b in &scene.boxes {
                        assert!(b.min[0] < b.max[0]);
                        assert!(b.min[1] < b.max[1]);
                        assert!(b.min[2] < b.max[2]);
                    }
                }
            }
        }
    }

    #[test]
    fn generation_is_deterministic() {
        let theme = theme_by_name("harbor-night").unwrap();
        let a = generate(42, theme, 11);
        let b = generate(42, theme, 11);
        assert_eq!(a.boxes, b.boxes);
        let c = generate(43, theme, 11);
        assert_ne!(a.boxes, c.boxes);
    }
}
