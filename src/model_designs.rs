//! The built-in 3D model templates, made of bones and cubes like any Blockbench model.
//! All designs are original, with no brands. Units are model pixels (16 = one block).
//! In the file +x is the model's left, -z is its front and y is up.

use crate::art::Rgba;

pub type V3 = [f32; 3];

/// How a cube's texture is painted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    Paint,
    Metal,
    Chrome,
    Glass,
    Tire,
    Light,
    Plank,
    Log,
    Stone,
    Brick,
    Shingle,
    Plaster,
    Scales,
    Belly,
    Membrane,
    Fabric,
    Rubber,
    Screen,
    Horn,
    Teeth,
    Eye,
}

#[derive(Clone, Copy, Debug)]
pub struct Mat {
    pub c: Rgba,
    pub s: Style,
}

const fn m(r: u8, g: u8, b: u8, s: Style) -> Mat {
    Mat { c: [r, g, b, 255], s }
}

#[derive(Clone, Debug)]
pub struct BoneDef {
    pub name: &'static str,
    pub parent: Option<&'static str>,
    pub pivot: V3,
    pub rot: V3,
}

#[derive(Clone, Debug)]
pub struct CubeDef {
    pub bone: &'static str,
    pub o: V3,
    pub s: V3,
    pub m: Mat,
    /// Rotation and its pivot.
    pub rot: Option<(V3, V3)>,
    pub inflate: f32,
}

#[derive(Default)]
pub struct Build {
    pub bones: Vec<BoneDef>,
    pub cubes: Vec<CubeDef>,
}

impl Build {
    fn bone(&mut self, name: &'static str, parent: Option<&'static str>, pivot: V3) -> &mut Self {
        self.bones.push(BoneDef { name, parent, pivot, rot: [0.0; 3] });
        self
    }
    fn bone_r(&mut self, name: &'static str, parent: Option<&'static str>, pivot: V3, rot: V3) -> &mut Self {
        self.bones.push(BoneDef { name, parent, pivot, rot });
        self
    }
    fn c(&mut self, bone: &'static str, o: V3, s: V3, m: Mat) -> &mut Self {
        self.cubes.push(CubeDef { bone, o, s, m, rot: None, inflate: 0.0 });
        self
    }
    fn ci(&mut self, bone: &'static str, o: V3, s: V3, m: Mat, inflate: f32) -> &mut Self {
        self.cubes.push(CubeDef { bone, o, s, m, rot: None, inflate });
        self
    }
    fn cr(&mut self, bone: &'static str, o: V3, s: V3, m: Mat, rot: V3, pivot: V3) -> &mut Self {
        self.cubes.push(CubeDef { bone, o, s, m, rot: Some((rot, pivot)), inflate: 0.0 });
        self
    }
    /// A cube on the left (+x) and its mirror on the right.
    fn pair(&mut self, left: &'static str, right: &'static str, o: V3, s: V3, m: Mat) -> &mut Self {
        self.c(left, o, s, m);
        self.c(right, [-(o[0] + s[0]), o[1], o[2]], s, m)
    }
    /// A turned cube on the left and its mirror on the right (y and z turns flip).
    #[allow(clippy::too_many_arguments)]
    fn pair_r(&mut self, left: &'static str, right: &'static str, o: V3, s: V3, m: Mat, rot: V3, pivot: V3) -> &mut Self {
        self.cr(left, o, s, m, rot, pivot);
        self.cr(right, [-(o[0] + s[0]), o[1], o[2]], s, m, [rot[0], -rot[1], -rot[2]], [-pivot[0], pivot[1], pivot[2]])
    }
}

use Style::*;

const GLASS: Mat = m(96, 150, 178, Glass);
const TIRE: Mat = m(34, 35, 38, Tire);
const RUBBER: Mat = m(42, 43, 47, Rubber);
const CHROME: Mat = m(196, 202, 210, Chrome);
const HEADLIGHT: Mat = m(255, 244, 200, Light);
const TAILLIGHT: Mat = m(220, 40, 36, Light);
const DARK_METAL: Mat = m(58, 62, 70, Metal);

fn car() -> Build {
    let body = m(36, 120, 214, Paint);
    let trim = RUBBER;
    let mut b = Build::default();
    b.bone("root", None, [0.0, 0.0, 0.0]).bone("body", Some("root"), [0.0, 6.0, 0.0]);
    for (n, z) in [("wheel_front_left", -13.0), ("wheel_back_left", 13.0)] {
        b.bone(n, Some("root"), [11.5, 4.0, z]);
    }
    for (n, z) in [("wheel_front_right", -13.0), ("wheel_back_right", 13.0)] {
        b.bone(n, Some("root"), [-11.5, 4.0, z]);
    }
    b.c("body", [-11.0, 3.0, -20.0], [22.0, 6.0, 40.0], body) // lower body
        .c("body", [-10.0, 9.0, -20.0], [20.0, 2.0, 11.0], body) // hood
        .c("body", [-10.0, 9.0, 9.0], [20.0, 3.0, 11.0], body) // boot
        .c("body", [-9.0, 9.0, -9.0], [18.0, 7.0, 18.0], GLASS) // cabin glass
        .c("body", [-10.0, 16.0, -7.0], [20.0, 1.0, 14.0], body) // roof
        .c("body", [-9.0, 15.0, -9.0], [18.0, 1.0, 2.0], body) // windscreen top
        .pair("body", "body", [9.0, 9.0, -9.0], [1.0, 7.0, 2.0], body) // front pillars
        .pair("body", "body", [9.0, 9.0, -1.0], [1.0, 7.0, 2.0], body) // middle pillars
        .pair("body", "body", [9.0, 9.0, 7.0], [1.0, 7.0, 2.0], body) // back pillars
        .c("body", [-11.0, 2.0, -21.0], [22.0, 3.0, 1.0], trim) // front bumper
        .c("body", [-11.0, 2.0, 20.0], [22.0, 3.0, 1.0], trim) // back bumper
        .c("body", [-4.0, 5.0, -21.0], [8.0, 3.0, 1.0], DARK_METAL) // grille
        .pair("body", "body", [5.0, 6.0, -21.0], [4.0, 2.0, 1.0], HEADLIGHT)
        .pair("body", "body", [6.0, 7.0, 20.0], [4.0, 2.0, 1.0], TAILLIGHT)
        .c("body", [-3.0, 5.0, 20.5], [6.0, 2.0, 1.0], m(235, 235, 225, Paint)) // number plate
        .pair("body", "body", [11.0, 11.0, -8.0], [1.0, 2.0, 2.0], body) // mirrors
        .c("body", [-9.0, 13.0, 18.0], [18.0, 1.0, 3.0], trim) // spoiler
        .pair("body", "body", [6.0, 12.0, 19.0], [1.0, 1.0, 1.0], trim)
        .pair("body", "body", [11.0, 4.0, -2.0], [0.5, 1.0, 6.0], CHROME) // door handles strip
        .c("body", [-11.0, 1.0, -9.0], [22.0, 2.0, 18.0], DARK_METAL); // underside
    for (n, z, x) in
        [("wheel_front_left", -13.0, 10.0), ("wheel_back_left", 13.0, 10.0), ("wheel_front_right", -13.0, -13.0), ("wheel_back_right", 13.0, -13.0)]
    {
        b.c(n, [x, 0.0, z - 4.0], [3.0, 8.0, 8.0], TIRE);
    }
    b
}

fn plane() -> Build {
    let white = m(232, 234, 238, Paint);
    let red = m(206, 52, 44, Paint);
    let mut b = Build::default();
    b.bone("root", None, [0.0, 0.0, 0.0])
        .bone("body", Some("root"), [0.0, 9.0, 0.0])
        .bone_r("propeller", Some("body"), [0.0, 9.0, -20.0], [0.0, 0.0, 30.0])
        .bone("gear", Some("body"), [0.0, 4.0, -9.0])
        .bone("rudder", Some("body"), [0.0, 12.0, 20.0]);
    b.c("body", [-4.0, 5.0, -16.0], [8.0, 8.0, 26.0], white) // fuselage
        .c("body", [-3.0, 6.0, 10.0], [6.0, 6.0, 7.0], white) // tail cone
        .c("body", [-2.0, 7.0, 17.0], [4.0, 4.0, 4.0], white)
        .c("body", [-4.0, 5.0, -19.0], [8.0, 8.0, 3.0], red) // engine cowl
        .c("body", [-3.0, 6.0, -20.0], [6.0, 6.0, 1.0], DARK_METAL)
        .ci("body", [-4.0, 8.0, -16.0], [8.0, 1.0, 37.0], red, 0.05) // side stripe
        .c("body", [-3.0, 13.0, -9.0], [6.0, 3.0, 8.0], GLASS) // canopy
        .c("body", [-2.0, 16.0, -8.0], [4.0, 1.0, 6.0], GLASS)
        .c("body", [-3.0, 13.0, -1.0], [6.0, 2.0, 3.0], white)
        .c("body", [-22.0, 7.0, -8.0], [44.0, 2.0, 9.0], white) // main wing
        .pair("body", "body", [22.0, 7.0, -8.0], [3.0, 2.0, 9.0], red) // wing tips
        .pair("body", "body", [17.0, 7.0, -9.0], [1.0, 1.0, 1.0], m(80, 220, 90, Light)) // nav lights
        .c("body", [-10.0, 9.0, 16.0], [20.0, 1.0, 5.0], white) // tail wing
        .pair("body", "body", [10.0, 9.0, 16.0], [2.0, 1.0, 5.0], red)
        .c("rudder", [-1.0, 11.0, 15.0], [2.0, 9.0, 6.0], red) // fin
        .c("rudder", [-1.0, 20.0, 17.0], [2.0, 1.0, 4.0], red)
        .c("propeller", [-1.0, 8.0, -22.0], [2.0, 2.0, 2.0], CHROME) // spinner
        .c("propeller", [-1.0, 1.0, -21.0], [2.0, 16.0, 1.0], m(70, 64, 58, Plank)) // blades
        .pair("gear", "gear", [5.0, 3.0, -10.0], [1.0, 4.0, 1.0], DARK_METAL) // struts
        .pair("gear", "gear", [5.0, 0.0, -11.0], [2.0, 4.0, 4.0], TIRE)
        .c("body", [-1.0, 3.0, 18.0], [2.0, 4.0, 1.0], DARK_METAL)
        .c("body", [-1.0, 1.0, 17.0], [2.0, 2.0, 2.0], TIRE);
    b
}

fn helicopter() -> Build {
    let paint = m(48, 140, 88, Paint);
    let stripe = m(240, 196, 60, Paint);
    let mut b = Build::default();
    b.bone("root", None, [0.0, 0.0, 0.0]).bone("body", Some("root"), [0.0, 8.0, 0.0]).bone_r("rotor", Some("body"), [0.0, 21.0, -2.0], [0.0, 20.0, 0.0]).bone(
        "tail_rotor",
        Some("body"),
        [3.0, 15.0, 26.0],
    );
    b.c("body", [-6.0, 4.0, -12.0], [12.0, 10.0, 16.0], paint) // cabin
        .c("body", [-5.0, 4.0, -17.0], [10.0, 9.0, 5.0], GLASS) // nose glass
        .c("body", [-4.0, 4.0, -19.0], [8.0, 5.0, 2.0], paint) // chin
        .c("body", [-4.0, 13.0, -16.0], [8.0, 1.0, 4.0], paint)
        .ci("body", [-6.0, 8.0, -12.0], [12.0, 1.0, 16.0], stripe, 0.05)
        .pair("body", "body", [5.5, 8.0, -10.0], [1.0, 5.0, 7.0], GLASS) // side windows
        .c("body", [-4.0, 14.0, -8.0], [8.0, 4.0, 11.0], m(120, 128, 136, Metal)) // engine
        .pair("body", "body", [4.0, 15.0, 0.0], [1.0, 2.0, 2.0], DARK_METAL) // exhausts
        .c("body", [-1.0, 18.0, -3.0], [2.0, 3.0, 2.0], DARK_METAL) // mast
        .c("body", [-2.0, 9.0, 4.0], [4.0, 4.0, 22.0], paint) // tail boom
        .ci("body", [-2.0, 11.0, 4.0], [4.0, 1.0, 22.0], stripe, 0.05)
        .c("body", [-1.0, 10.0, 24.0], [2.0, 10.0, 4.0], paint) // fin
        .c("body", [-5.0, 10.0, 22.0], [10.0, 1.0, 3.0], paint) // tail wing
        .c("rotor", [-2.0, 21.0, -4.0], [4.0, 1.0, 4.0], DARK_METAL) // hub
        .c("rotor", [-22.0, 21.5, -3.0], [44.0, 0.5, 2.0], m(60, 64, 70, Metal)) // blades
        .c("rotor", [-1.0, 21.5, -24.0], [2.0, 0.5, 44.0], m(60, 64, 70, Metal))
        .c("tail_rotor", [2.0, 14.0, 25.0], [1.0, 2.0, 2.0], DARK_METAL)
        .c("tail_rotor", [2.5, 10.0, 25.5], [0.5, 10.0, 1.0], m(60, 64, 70, Metal))
        .pair("body", "body", [6.0, 0.0, -15.0], [1.0, 1.0, 22.0], DARK_METAL) // skids
        .pair("body", "body", [6.0, 1.0, -15.5], [1.0, 1.0, 1.0], DARK_METAL)
        .pair("body", "body", [5.0, 1.0, -8.0], [1.0, 3.0, 1.0], DARK_METAL)
        .pair("body", "body", [5.0, 1.0, 2.0], [1.0, 3.0, 1.0], DARK_METAL);
    b
}

fn boat() -> Build {
    let hull = m(36, 64, 120, Paint);
    let keel = m(170, 50, 44, Paint);
    let deck = m(176, 128, 78, Plank);
    let sail = m(240, 238, 228, Fabric);
    let mut b = Build::default();
    b.bone("root", None, [0.0, 0.0, 0.0]).bone("hull", Some("root"), [0.0, 4.0, 0.0]).bone("mast", Some("hull"), [0.0, 9.0, 3.0]).bone(
        "rudder",
        Some("hull"),
        [0.0, 4.0, 18.0],
    );
    b.c("hull", [-7.0, 0.0, -14.0], [14.0, 3.0, 30.0], keel)
        .c("hull", [-9.0, 3.0, -16.0], [18.0, 5.0, 34.0], hull)
        .c("hull", [-7.0, 3.0, -20.0], [14.0, 5.0, 4.0], hull)
        .c("hull", [-5.0, 3.0, -23.0], [10.0, 5.0, 3.0], hull)
        .c("hull", [-3.0, 4.0, -25.0], [6.0, 4.0, 2.0], hull)
        .c("hull", [-1.0, 5.0, -26.0], [2.0, 3.0, 1.0], hull)
        .ci("hull", [-9.0, 6.0, -16.0], [18.0, 1.0, 34.0], m(236, 236, 230, Paint), 0.05) // white band
        .c("hull", [-8.0, 8.0, -15.0], [16.0, 1.0, 32.0], deck)
        .c("hull", [-6.0, 8.0, -19.0], [12.0, 1.0, 4.0], deck)
        .c("hull", [-4.0, 8.0, -22.0], [8.0, 1.0, 3.0], deck)
        .pair("hull", "hull", [8.0, 8.0, -15.0], [1.0, 2.0, 32.0], m(150, 104, 60, Plank)) // rails
        .c("hull", [-5.0, 9.0, -12.0], [10.0, 5.0, 9.0], m(236, 236, 230, Paint)) // cabin
        .c("hull", [-6.0, 14.0, -13.0], [12.0, 1.0, 11.0], m(150, 104, 60, Plank))
        .c("hull", [-4.0, 10.0, -13.0], [8.0, 3.0, 1.0], GLASS)
        .pair("hull", "hull", [4.5, 10.0, -11.0], [1.0, 3.0, 2.0], GLASS)
        .pair("hull", "hull", [4.5, 10.0, -7.0], [1.0, 3.0, 2.0], GLASS)
        .c("rudder", [-1.0, 0.0, 17.0], [2.0, 6.0, 3.0], m(120, 84, 50, Plank))
        .c("mast", [-1.0, 9.0, 2.0], [2.0, 32.0, 2.0], m(150, 104, 60, Log))
        .c("mast", [-1.0, 12.0, 4.0], [2.0, 2.0, 14.0], m(150, 104, 60, Log)) // boom
        .c("mast", [-0.5, 14.0, 4.0], [1.0, 6.0, 13.0], sail)
        .c("mast", [-0.5, 20.0, 4.0], [1.0, 6.0, 10.0], sail)
        .c("mast", [-0.5, 26.0, 4.0], [1.0, 6.0, 7.0], sail)
        .c("mast", [-0.5, 32.0, 4.0], [1.0, 6.0, 4.0], sail)
        .c("mast", [-1.0, 41.0, 1.0], [2.0, 3.0, 4.0], m(210, 50, 44, Fabric)); // flag
    b
}

fn train() -> Build {
    let green = m(40, 96, 66, Paint);
    let black = m(36, 38, 42, Metal);
    let red = m(180, 44, 38, Paint);
    let gold = m(214, 170, 60, Chrome);
    let mut b = Build::default();
    b.bone("root", None, [0.0, 0.0, 0.0]).bone("body", Some("root"), [0.0, 8.0, 0.0]);
    for (i, z) in [-14.0f32, -4.0, 6.0].iter().enumerate() {
        let (l, r) = [("wheel_left_1", "wheel_right_1"), ("wheel_left_2", "wheel_right_2"), ("wheel_left_3", "wheel_right_3")][i];
        b.bone(l, Some("root"), [9.0, 4.0, *z]).bone(r, Some("root"), [-9.0, 4.0, *z]);
        b.pair(l, r, [8.0, 0.0, z - 4.0], [2.0, 8.0, 8.0], TIRE);
    }
    b.c("body", [-8.0, 4.0, -21.0], [16.0, 3.0, 42.0], black) // frame
        .c("body", [-6.0, 7.0, -20.0], [12.0, 11.0, 22.0], green) // boiler
        .c("body", [-7.0, 8.0, -20.0], [14.0, 9.0, 22.0], green)
        .ci("body", [-6.0, 7.0, -14.0], [12.0, 11.0, 1.0], gold, 0.15) // bands
        .ci("body", [-6.0, 7.0, -6.0], [12.0, 11.0, 1.0], gold, 0.15)
        .c("body", [-6.0, 8.0, -22.0], [12.0, 9.0, 2.0], black) // smokebox door
        .c("body", [-2.0, 18.0, -18.0], [4.0, 6.0, 4.0], black) // chimney
        .c("body", [-3.0, 24.0, -19.0], [6.0, 1.0, 6.0], black)
        .c("body", [-2.0, 18.0, -10.0], [4.0, 3.0, 4.0], gold) // dome
        .c("body", [-2.0, 13.0, -24.0], [4.0, 3.0, 2.0], HEADLIGHT)
        .c("body", [-8.0, 7.0, 2.0], [16.0, 16.0, 13.0], red) // cab
        .c("body", [-9.0, 23.0, 1.0], [18.0, 1.0, 15.0], black)
        .pair("body", "body", [7.5, 15.0, 5.0], [1.0, 5.0, 6.0], GLASS)
        .pair("body", "body", [3.0, 18.0, 1.5], [3.0, 3.0, 1.0], GLASS)
        .c("body", [-8.0, 4.0, 15.0], [16.0, 9.0, 6.0], black) // coal box
        .c("body", [-7.0, 13.0, 16.0], [14.0, 2.0, 4.0], m(24, 24, 26, Stone))
        .c("body", [-7.0, 1.0, -25.0], [14.0, 3.0, 4.0], red) // cowcatcher
        .c("body", [-5.0, 0.0, -27.0], [10.0, 2.0, 2.0], red)
        .pair("body", "body", [5.0, 5.0, -23.0], [2.0, 2.0, 2.0], CHROME) // buffers
        .pair("body", "body", [10.0, 3.0, -15.0], [1.0, 1.0, 22.0], CHROME); // rods
    b
}

fn rocket() -> Build {
    let white = m(232, 234, 238, Paint);
    let red = m(210, 60, 46, Paint);
    let mut b = Build::default();
    b.bone("root", None, [0.0, 0.0, 0.0]).bone("body", Some("root"), [0.0, 0.0, 0.0]).bone("flame", Some("body"), [0.0, 4.0, 0.0]);
    b.c("body", [-5.0, 8.0, -5.0], [10.0, 30.0, 10.0], white)
        .c("body", [-6.0, 9.0, -4.0], [12.0, 28.0, 8.0], white)
        .c("body", [-4.0, 9.0, -6.0], [8.0, 28.0, 12.0], white)
        .ci("body", [-6.0, 30.0, -4.0], [12.0, 2.0, 8.0], red, 0.05)
        .ci("body", [-4.0, 30.0, -6.0], [8.0, 2.0, 12.0], red, 0.05)
        .ci("body", [-6.0, 14.0, -4.0], [12.0, 1.0, 8.0], m(40, 44, 52, Paint), 0.05)
        .ci("body", [-4.0, 14.0, -6.0], [8.0, 1.0, 12.0], m(40, 44, 52, Paint), 0.05)
        .c("body", [-4.0, 38.0, -4.0], [8.0, 4.0, 8.0], red) // nose
        .c("body", [-3.0, 42.0, -3.0], [6.0, 3.0, 6.0], red)
        .c("body", [-2.0, 45.0, -2.0], [4.0, 2.0, 4.0], red)
        .c("body", [-1.0, 47.0, -1.0], [2.0, 3.0, 2.0], CHROME)
        .c("body", [-2.0, 23.0, -7.0], [4.0, 4.0, 1.0], GLASS) // window
        .ci("body", [-3.0, 22.0, -6.6], [6.0, 6.0, 0.5], CHROME, 0.0)
        .c("body", [-4.0, 4.0, -4.0], [8.0, 4.0, 8.0], DARK_METAL) // engine
        .c("body", [-5.0, 0.0, -5.0], [10.0, 4.0, 10.0], m(44, 46, 52, Metal))
        .c("flame", [-3.0, -6.0, -3.0], [6.0, 6.0, 6.0], m(255, 170, 40, Light))
        .c("flame", [-2.0, -10.0, -2.0], [4.0, 4.0, 4.0], m(255, 220, 90, Light))
        .pair("body", "body", [6.0, 2.0, -1.0], [5.0, 14.0, 2.0], red) // fins
        .pair("body", "body", [11.0, 0.0, -1.0], [2.0, 8.0, 2.0], red)
        .c("body", [-1.0, 2.0, 6.0], [2.0, 14.0, 5.0], red)
        .c("body", [-1.0, 0.0, 11.0], [2.0, 8.0, 2.0], red)
        .c("body", [-1.0, 2.0, -11.0], [2.0, 14.0, 5.0], red)
        .c("body", [-1.0, 0.0, -13.0], [2.0, 8.0, 2.0], red);
    b
}

fn robot() -> Build {
    let steel = m(150, 162, 178, Metal);
    let dark = m(62, 68, 80, Metal);
    let glow = m(80, 230, 220, Light);
    let accent = m(240, 150, 40, Paint);
    let mut b = Build::default();
    b.bone("root", None, [0.0, 0.0, 0.0])
        .bone("body", Some("root"), [0.0, 14.0, 0.0])
        .bone("head", Some("body"), [0.0, 27.0, 0.0])
        .bone("left_arm", Some("body"), [8.0, 25.0, 0.0])
        .bone("right_arm", Some("body"), [-8.0, 25.0, 0.0])
        .bone("left_leg", Some("root"), [3.0, 14.0, 0.0])
        .bone("right_leg", Some("root"), [-3.0, 14.0, 0.0]);
    b.c("body", [-6.0, 16.0, -3.5], [12.0, 11.0, 7.0], steel)
        .c("body", [-4.0, 19.0, -4.5], [8.0, 6.0, 1.0], m(24, 30, 40, Screen))
        .c("body", [-6.0, 14.0, -3.0], [12.0, 2.0, 6.0], dark) // belt
        .c("body", [-1.0, 14.0, -3.5], [2.0, 2.0, 1.0], accent)
        .c("body", [-4.0, 17.0, 3.5], [8.0, 8.0, 3.0], dark) // backpack
        .pair("body", "body", [1.0, 18.0, 6.5], [2.0, 2.0, 1.0], glow)
        .c("head", [-1.5, 27.0, -1.5], [3.0, 1.0, 3.0], dark) // neck
        .c("head", [-5.0, 28.0, -5.0], [10.0, 8.0, 10.0], steel)
        .c("head", [-4.0, 31.0, -6.0], [8.0, 3.0, 1.0], glow) // visor
        .c("head", [-2.0, 29.0, -5.5], [4.0, 1.0, 1.0], dark) // mouth grille
        .pair("head", "head", [5.0, 30.0, -2.0], [1.0, 4.0, 4.0], dark) // ear bolts
        .c("head", [-0.5, 36.0, -0.5], [1.0, 4.0, 1.0], dark) // antenna
        .c("head", [-1.0, 40.0, -1.0], [2.0, 2.0, 2.0], m(240, 60, 50, Light))
        .c("left_arm", [6.0, 23.0, -3.0], [5.0, 4.0, 6.0], accent) // shoulder
        .c("left_arm", [7.0, 16.0, -2.0], [3.0, 7.0, 4.0], steel)
        .c("left_arm", [6.5, 15.0, -2.5], [4.0, 2.0, 5.0], dark)
        .c("left_arm", [7.0, 11.0, -2.0], [3.0, 4.0, 4.0], steel)
        .c("left_arm", [6.5, 8.0, -3.0], [4.0, 3.0, 5.0], dark) // hand
        .c("right_arm", [-11.0, 23.0, -3.0], [5.0, 4.0, 6.0], accent)
        .c("right_arm", [-10.0, 16.0, -2.0], [3.0, 7.0, 4.0], steel)
        .c("right_arm", [-10.5, 15.0, -2.5], [4.0, 2.0, 5.0], dark)
        .c("right_arm", [-10.0, 11.0, -2.0], [3.0, 4.0, 4.0], steel)
        .c("right_arm", [-10.5, 8.0, -3.0], [4.0, 3.0, 5.0], dark)
        .c("left_leg", [1.0, 8.0, -2.0], [4.0, 6.0, 4.0], steel)
        .c("left_leg", [0.5, 6.0, -2.5], [5.0, 2.0, 5.0], dark) // knee
        .c("left_leg", [1.0, 2.0, -2.0], [4.0, 4.0, 4.0], steel)
        .c("left_leg", [0.5, 0.0, -4.0], [5.0, 2.0, 7.0], accent) // foot
        .c("right_leg", [-5.0, 8.0, -2.0], [4.0, 6.0, 4.0], steel)
        .c("right_leg", [-5.5, 6.0, -2.5], [5.0, 2.0, 5.0], dark)
        .c("right_leg", [-5.0, 2.0, -2.0], [4.0, 4.0, 4.0], steel)
        .c("right_leg", [-5.5, 0.0, -4.0], [5.0, 2.0, 7.0], accent);
    b
}

fn dragon() -> Build {
    let scales = m(52, 128, 74, Scales);
    let belly = m(212, 190, 120, Belly);
    let dark = m(32, 84, 50, Scales);
    let horn = m(226, 214, 180, Horn);
    let wing = m(60, 110, 92, Membrane);
    let eye = m(255, 210, 40, Eye);
    let mut b = Build::default();
    b.bone("root", None, [0.0, 0.0, 0.0])
        .bone("body", Some("root"), [0.0, 14.0, 0.0])
        .bone("neck", Some("body"), [0.0, 17.0, -12.0])
        .bone("head", Some("neck"), [0.0, 21.0, -22.0])
        .bone("jaw", Some("head"), [0.0, 18.0, -26.0])
        .bone("tail", Some("body"), [0.0, 15.0, 14.0])
        .bone("tail_end", Some("tail"), [0.0, 15.0, 26.0])
        .bone_r("left_wing", Some("body"), [6.0, 20.0, -4.0], [0.0, 0.0, -35.0])
        .bone_r("right_wing", Some("body"), [-6.0, 20.0, -4.0], [0.0, 0.0, 35.0])
        .bone("left_front_leg", Some("body"), [6.0, 11.0, -8.0])
        .bone("right_front_leg", Some("body"), [-6.0, 11.0, -8.0])
        .bone("left_back_leg", Some("body"), [6.0, 12.0, 9.0])
        .bone("right_back_leg", Some("body"), [-6.0, 12.0, 9.0]);
    b.c("body", [-6.0, 10.0, -12.0], [12.0, 10.0, 26.0], scales).c("body", [-5.0, 9.0, -11.0], [10.0, 1.0, 24.0], belly);
    for z in [-10.0, -4.0, 2.0, 8.0] {
        b.c("body", [-1.0, 20.0, z], [2.0, 2.0, 3.0], horn);
    }
    b.c("neck", [-3.5, 13.0, -18.0], [7.0, 8.0, 7.0], scales)
        .c("neck", [-3.0, 16.0, -22.0], [6.0, 7.0, 5.0], scales)
        .c("neck", [-1.0, 23.0, -20.0], [2.0, 2.0, 3.0], horn)
        .c("head", [-4.0, 19.0, -30.0], [8.0, 7.0, 9.0], scales)
        .c("head", [-3.0, 19.0, -36.0], [6.0, 4.0, 6.0], scales) // snout
        .c("head", [-2.5, 23.0, -35.0], [5.0, 1.0, 4.0], dark)
        .pair("head", "head", [1.0, 22.0, -36.5], [1.0, 1.0, 1.0], m(20, 30, 24, Rubber)) // nostrils
        .c("head", [-3.0, 18.0, -35.5], [6.0, 1.0, 5.0], m(240, 236, 220, Teeth))
        .pair("head", "head", [3.8, 22.0, -29.0], [0.4, 1.0, 2.0], eye)
        .pair_r("head", "head", [1.5, 25.0, -24.0], [2.0, 2.0, 7.0], horn, [30.0, 10.0, 0.0], [2.5, 26.0, -23.0])
        .c("jaw", [-3.0, 16.0, -35.0], [6.0, 2.0, 9.0], dark)
        .c("tail", [-3.0, 11.0, 14.0], [6.0, 7.0, 12.0], scales)
        .c("tail", [-1.0, 18.0, 17.0], [2.0, 2.0, 3.0], horn)
        .c("tail_end", [-2.0, 12.0, 26.0], [4.0, 5.0, 11.0], scales)
        .c("tail_end", [-1.0, 17.0, 29.0], [2.0, 1.0, 3.0], horn)
        .c("tail_end", [-3.0, 13.0, 37.0], [6.0, 1.0, 6.0], dark)
        .c("left_front_leg", [4.0, 3.0, -10.0], [4.0, 9.0, 4.0], scales)
        .c("left_front_leg", [3.5, 0.0, -12.0], [5.0, 3.0, 6.0], dark)
        .c("right_front_leg", [-8.0, 3.0, -10.0], [4.0, 9.0, 4.0], scales)
        .c("right_front_leg", [-8.5, 0.0, -12.0], [5.0, 3.0, 6.0], dark)
        .c("left_back_leg", [4.0, 6.0, 5.0], [5.0, 9.0, 8.0], scales)
        .c("left_back_leg", [4.5, 2.0, 7.0], [4.0, 4.0, 4.0], scales)
        .c("left_back_leg", [4.0, 0.0, 5.0], [5.0, 2.0, 6.0], dark)
        .c("right_back_leg", [-9.0, 6.0, 5.0], [5.0, 9.0, 8.0], scales)
        .c("right_back_leg", [-8.5, 2.0, 7.0], [4.0, 4.0, 4.0], scales)
        .c("right_back_leg", [-9.0, 0.0, 5.0], [5.0, 2.0, 6.0], dark)
        // wings: a bony arm with the skin behind it
        .c("left_wing", [6.0, 20.0, -5.0], [24.0, 2.0, 2.0], dark)
        .c("left_wing", [6.0, 20.5, -3.0], [22.0, 1.0, 10.0], wing)
        .c("left_wing", [6.0, 20.5, 7.0], [16.0, 1.0, 5.0], wing)
        .c("left_wing", [6.0, 20.5, 12.0], [8.0, 1.0, 3.0], wing)
        .c("left_wing", [29.0, 20.0, -6.0], [2.0, 2.0, 2.0], horn)
        .c("right_wing", [-30.0, 20.0, -5.0], [24.0, 2.0, 2.0], dark)
        .c("right_wing", [-28.0, 20.5, -3.0], [22.0, 1.0, 10.0], wing)
        .c("right_wing", [-22.0, 20.5, 7.0], [16.0, 1.0, 5.0], wing)
        .c("right_wing", [-14.0, 20.5, 12.0], [8.0, 1.0, 3.0], wing)
        .c("right_wing", [-31.0, 20.0, -6.0], [2.0, 2.0, 2.0], horn);
    b
}

fn dinosaur() -> Build {
    let skin = m(104, 150, 70, Scales);
    let dark = m(70, 108, 48, Scales);
    let belly = m(214, 200, 140, Belly);
    let eye = m(250, 190, 40, Eye);
    let mut b = Build::default();
    b.bone("root", None, [0.0, 0.0, 0.0])
        .bone("body", Some("root"), [0.0, 18.0, 0.0])
        .bone("head", Some("body"), [0.0, 25.0, -14.0])
        .bone("jaw", Some("head"), [0.0, 23.0, -20.0])
        .bone("left_arm", Some("body"), [5.0, 20.0, -11.0])
        .bone("right_arm", Some("body"), [-5.0, 20.0, -11.0])
        .bone("left_leg", Some("root"), [5.0, 16.0, 0.0])
        .bone("right_leg", Some("root"), [-5.0, 16.0, 0.0])
        .bone("tail", Some("body"), [0.0, 20.0, 10.0])
        .bone("tail_end", Some("tail"), [0.0, 20.0, 30.0]);
    b.c("body", [-6.0, 13.0, -10.0], [12.0, 13.0, 20.0], skin)
        .c("body", [-5.0, 12.0, -9.0], [10.0, 1.0, 17.0], belly)
        .c("body", [-5.0, 15.0, -14.0], [10.0, 11.0, 4.0], skin) // chest
        .c("body", [-4.0, 14.0, -14.5], [8.0, 8.0, 1.0], belly)
        .c("head", [-4.0, 21.0, -19.0], [8.0, 9.0, 6.0], skin) // neck
        .c("head", [-5.0, 25.0, -29.0], [10.0, 8.0, 11.0], skin)
        .c("head", [-4.0, 25.0, -33.0], [8.0, 5.0, 4.0], skin) // snout
        .c("head", [-5.0, 32.0, -26.0], [10.0, 1.0, 4.0], dark) // brow
        .pair("head", "head", [4.8, 29.0, -25.0], [0.4, 2.0, 2.0], eye)
        .pair("head", "head", [1.0, 29.0, -33.5], [1.0, 1.0, 1.0], m(30, 36, 26, Rubber))
        .c("head", [-4.0, 24.0, -33.0], [8.0, 1.0, 9.0], m(244, 240, 226, Teeth))
        .c("jaw", [-4.0, 21.0, -32.0], [8.0, 3.0, 12.0], dark)
        .c("left_arm", [4.0, 16.0, -14.0], [2.0, 5.0, 2.0], skin)
        .c("left_arm", [4.0, 15.0, -15.0], [2.0, 1.0, 2.0], m(236, 230, 210, Horn))
        .c("right_arm", [-6.0, 16.0, -14.0], [2.0, 5.0, 2.0], skin)
        .c("right_arm", [-6.0, 15.0, -15.0], [2.0, 1.0, 2.0], m(236, 230, 210, Horn))
        .c("left_leg", [3.0, 8.0, -5.0], [5.0, 10.0, 9.0], skin)
        .c("left_leg", [4.0, 3.0, -1.0], [3.0, 5.0, 4.0], skin)
        .c("left_leg", [3.0, 0.0, -6.0], [5.0, 3.0, 9.0], dark)
        .c("right_leg", [-8.0, 8.0, -5.0], [5.0, 10.0, 9.0], skin)
        .c("right_leg", [-7.0, 3.0, -1.0], [3.0, 5.0, 4.0], skin)
        .c("right_leg", [-8.0, 0.0, -6.0], [5.0, 3.0, 9.0], dark)
        .c("tail", [-4.0, 16.0, 10.0], [8.0, 9.0, 12.0], skin)
        .c("tail", [-3.0, 17.0, 22.0], [6.0, 6.0, 9.0], skin)
        .c("tail_end", [-2.0, 18.0, 30.0], [4.0, 4.0, 9.0], skin)
        .c("tail_end", [-1.0, 19.0, 39.0], [2.0, 2.0, 6.0], dark);
    for z in [-8.0, -2.0, 4.0, 12.0, 20.0] {
        b.c(if z < 10.0 { "body" } else { "tail" }, [-1.0, if z < 10.0 { 26.0 } else { 25.0 }, z], [2.0, 2.0, 3.0], dark);
    }
    b
}

fn house() -> Build {
    let wall = m(232, 222, 196, Plaster);
    let log = m(118, 82, 50, Log);
    let roof = m(150, 60, 48, Shingle);
    let stone = m(128, 128, 132, Stone);
    let wood = m(140, 96, 58, Plank);
    let mut b = Build::default();
    b.bone("root", None, [0.0, 0.0, 0.0]).bone("house", Some("root"), [0.0, 0.0, 0.0]).bone("door", Some("house"), [3.0, 2.0, -14.0]);
    b.c("house", [-17.0, 0.0, -14.0], [34.0, 2.0, 28.0], stone).c("house", [-16.0, 2.0, -13.0], [32.0, 16.0, 26.0], wall);
    for (x, z) in [(-17.0, -14.0), (15.0, -14.0), (-17.0, 12.0), (15.0, 12.0)] {
        b.c("house", [x, 2.0, z], [2.0, 16.0, 2.0], log);
    }
    b.ci("house", [-16.0, 17.0, -13.0], [32.0, 1.0, 26.0], log, 0.1)
        .c("door", [-3.0, 2.0, -14.0], [6.0, 10.0, 1.0], wood)
        .c("door", [1.5, 6.0, -14.5], [1.0, 1.0, 0.5], CHROME)
        .c("house", [-4.0, 12.0, -14.0], [8.0, 1.0, 1.0], log)
        .pair("house", "house", [6.0, 8.0, -13.5], [6.0, 5.0, 1.0], GLASS)
        .pair("house", "house", [5.0, 7.0, -15.0], [8.0, 1.0, 2.0], wood)
        .pair("house", "house", [5.0, 13.0, -14.0], [8.0, 1.0, 1.0], log)
        .pair("house", "house", [15.5, 8.0, -4.0], [1.0, 5.0, 8.0], GLASS)
        .c("house", [-3.0, 8.0, 12.5], [6.0, 5.0, 1.0], GLASS)
        .c("house", [-19.0, 18.0, -16.0], [38.0, 2.0, 32.0], roof)
        .c("house", [-19.0, 20.0, -13.0], [38.0, 2.0, 26.0], roof)
        .c("house", [-19.0, 22.0, -10.0], [38.0, 2.0, 20.0], roof)
        .c("house", [-19.0, 24.0, -7.0], [38.0, 2.0, 14.0], roof)
        .c("house", [-19.0, 26.0, -4.0], [38.0, 2.0, 8.0], roof)
        .c("house", [-19.0, 28.0, -1.0], [38.0, 1.0, 2.0], m(110, 44, 36, Shingle))
        .c("house", [8.0, 22.0, 3.0], [4.0, 10.0, 4.0], m(160, 74, 56, Brick))
        .c("house", [7.0, 32.0, 2.0], [6.0, 1.0, 6.0], stone)
        .c("house", [-5.0, 0.0, -18.0], [10.0, 2.0, 4.0], stone) // step
        .c("house", [-6.0, 13.0, -19.0], [12.0, 1.0, 5.0], wood) // porch roof
        .pair("house", "house", [5.0, 2.0, -19.0], [1.0, 11.0, 1.0], log)
        .c("house", [4.0, 9.0, -15.5], [1.0, 2.0, 1.0], m(255, 214, 120, Light))
        .pair("house", "house", [6.0, 2.0, -16.0], [6.0, 3.0, 2.0], m(70, 130, 60, Scales)); // bushes
    b
}

pub fn design(key: &str) -> Build {
    match key {
        "car" => car(),
        "plane" => plane(),
        "helicopter" => helicopter(),
        "boat" => boat(),
        "train" => train(),
        "rocket" => rocket(),
        "dragon" => dragon(),
        "dinosaur" => dinosaur(),
        "house" => house(),
        _ => robot(),
    }
}
