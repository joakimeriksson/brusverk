//! Library of native (hand-written, fast) sound generators.
//!
//! Every generator is a [`crate::model::Generator`]; [`create`] returns it as a boxed
//! [`Model`] so bindings can treat native and file-defined models identically.

pub mod ambient;
pub mod animal_calls;
pub mod animals;
pub mod birdsong;
pub mod chip;
pub mod fantasy;
pub mod foley;
pub mod landscape;
pub mod blast;
pub mod fx;
pub mod instruments;
pub mod jungle;
pub mod jungle_creatures;
pub mod jungle_kit;
pub mod music;
pub mod machines;
pub mod materials;
pub mod nature;
pub mod piston;
pub mod platformer;
pub mod primates;
pub mod sport;
pub mod ui;
pub mod vehicles;
pub mod voice;
pub mod water;
pub mod wildlife;
pub mod cozy;

use crate::model::{Generator, Model, ModelDesc, Native};

macro_rules! registry {
    ($($t:ty),* $(,)?) => {
        /// Names of all native generators.
        pub const NAMES: &[&str] = &[$(<$t as Generator>::NAME),*];

        /// Create a native generator by (case-insensitive) name.
        pub fn create(name: &str, sample_rate: f32) -> Option<Box<dyn Model>> {
            $( if name.eq_ignore_ascii_case(<$t as Generator>::NAME) {
                return Some(Box::new(Native::<$t>::new(sample_rate)));
            } )*
            None
        }

        /// Descriptions (inputs, params, presets) of all native generators.
        pub fn describe_all() -> Vec<ModelDesc> {
            vec![$(Native::<$t>::describe()),*]
        }
    };
}

registry!(
    vehicles::Jet,
    vehicles::Hover,
    vehicles::Combustion,
    piston::Piston,
    vehicles::Motor,
    vehicles::Rotor,
    vehicles::Scrape,
    vehicles::Tyre,
    nature::Wind,
    nature::Rain,
    nature::Fire,
    nature::Stream,
    nature::Ocean,
    ambient::Electric,
    ambient::Drone,
    ambient::Crowd,
    ambient::Radio,
    ambient::Siren,
    ambient::Beam,
    sport::Skate,
    fx::OneShot<fx::Laser>,
    fx::OneShot<fx::Plasma>,
    fx::OneShot<fx::Cannon>,
    fx::OneShot<fx::Rocket>,
    fx::OneShot<fx::MineDrop>,
    fx::OneShot<fx::MineBlast>,
    fx::OneShot<fx::Explosion>,
    blast::FuelBlast,
    fx::OneShot<fx::Impact>,
    fx::OneShot<fx::ShieldHit>,
    fx::OneShot<fx::ShieldUp>,
    fx::OneShot<fx::LockOn>,
    fx::OneShot<fx::Emp>,
    fx::OneShot<fx::Quake>,
    fx::OneShot<fx::Boost>,
    fx::OneShot<fx::Airbrake>,
    fx::OneShot<fx::Pickup>,
    fx::OneShot<fx::Beep>,
    fx::OneShot<fx::Bell>,
    fx::OneShot<fx::Finish>,
    fx::OneShot<fx::MetalCrash>,
    fx::OneShot<fx::MudSplash>,
    fx::OneShot<fx::SuspensionThud>,
    fx::OneShot<fx::Debris>,
    fx::OneShot<fx::RockHit>,
    fx::OneShot<fx::PuckStick>,
    fx::OneShot<fx::PuckBoards>,
    fx::OneShot<fx::PuckGlass>,
    fx::OneShot<fx::PuckPost>,
    fx::OneShot<fx::PuckPad>,
    fx::OneShot<fx::GoalHorn>,
    fx::OneShot<fx::Buzzer>,
    fx::OneShot<fx::OrganCharge>,
    fx::OneShot<fx::OrganLetsGo>,
    materials::Strike,
    materials::Roll,
    foley::Footstep,
    ui::Ui<ui::Hover>,
    ui::Ui<ui::Click>,
    ui::Ui<ui::ToggleOn>,
    ui::Ui<ui::ToggleOff>,
    ui::Ui<ui::Confirm>,
    ui::Ui<ui::Cancel>,
    ui::Ui<ui::Error>,
    ui::Ui<ui::Notify>,
    ui::Ui<ui::Open>,
    ui::Ui<ui::Close>,
    ui::Ui<ui::Slider>,
    ui::Ui<ui::Typing>,
    ui::Ui<ui::Coin>,
    ui::Ui<ui::Collect>,
    ui::Ui<ui::Combo>,
    ui::Ui<ui::LevelUp>,
    ui::Ui<ui::Countdown>,
    ui::Ui<ui::Go>,
    ui::Ui<ui::Fanfare>,
    birdsong::Bird,
    wildlife::Birds,
    wildlife::Insects,
    wildlife::Frogs,
    wildlife::Leaves,
    wildlife::Thunder,
    voice::Babble,
    voice::Creature<voice::Growl>,
    voice::Creature<voice::Roar>,
    voice::Creature<voice::Hiss>,
    voice::Creature<voice::Squeak>,
    voice::Creature<voice::ChirpCall>,
    voice::Creature<voice::Chatter>,
    voice::Idle,
    machines::Train,
    machines::Conveyor,
    machines::Press,
    machines::Clock,
    machines::Gears,
    machines::MusicBox,
    machines::Unlock,
    machines::Pneumatic,
    machines::Hydraulic,
    machines::Elevator,
    water::Splash,
    water::Swim,
    water::Boat,
    water::Underwater,
    water::Drip,
    water::Pour,
    primates::Primates,
    jungle::Jungle,
    animals::wolf::WolfHowl,
    animals::wolf::WolfYip,
    animals::wolf::WolfPack,
    animals::horse::Horse,
    animals::horse::HorseWhinny,
    animals::horse::HorseSnort,
    animals::horse::HorseBlow,
    animals::insects::InsectBuzz,
    animals::insects::InsectSwarm,
    animals::bats::BatColony,
    animals::snake::Snake,
    animals::big::ElephantTrumpet,
    animals::big::WhaleSong,
    animals::big::HyenaWhoop,
    landscape::Waterfall,
    landscape::Cave,
    landscape::LakeIce,
    landscape::Glacier,
    landscape::Icicle,
    landscape::Lava,
    landscape::Eruption,
    landscape::Desert,
    landscape::Swamp,
    landscape::Geyser,
    landscape::Rockslide,
    jungle_kit::Treasure,
    jungle_kit::JungleSting,
    jungle_kit::JungleUi,
    music::JungleMusic,
    platformer::Vine,
    platformer::ExplorerVoice,
    platformer::RopeBridge,
    platformer::Boulder,
    platformer::StoneDoor,
    platformer::PressurePlate,
    platformer::DartTrap,
    platformer::Spikes,
    platformer::Collapse,
    platformer::Bush,
    platformer::Quicksand,
    platformer::Mushroom,
    platformer::Climb,
    jungle_creatures::crocodile::Crocodile,
    jungle_creatures::jaguar::Jaguar,
    jungle_creatures::parrot::Parrot,
    jungle_creatures::parrot::Toucan,
    jungle_creatures::piranha::Piranha,
    chip::ChipSfx,
    chip::SidChip,
    music::styles::CozyMusic,
    music::styles::ExploreMusic,
    music::styles::ActionMusic,
    music::styles::FantasyMusic,
    music::styles::TitleMusic,
    music::styles::ChipMusic,
    fantasy::Swing,
    fantasy::BladeClang,
    fantasy::BladeDraw,
    fantasy::StaffKnock,
    fantasy::ShieldBlock,
    fantasy::Bow,
    fantasy::ArrowHit,
    fantasy::Armour,
    fantasy::SpellCharge,
    fantasy::SpellCast,
    fantasy::Heal,
    fantasy::Teleport,
    fantasy::MagicShield,
    fantasy::Enchant,
    fantasy::Portal,
    fantasy::Crystal,
    fantasy::Potion,
    fantasy::Cauldron,
    fantasy::Page,
    fantasy::Chest,
    fantasy::Torch,
    fantasy::Lever,
    fantasy::Portcullis,
    cozy::wood::Chop,
    cozy::wood::Saw,
    cozy::wood::Hammer,
    cozy::kitchen::Sizzle,
    cozy::kitchen::Boil,
    cozy::kitchen::Kettle,
    cozy::home::Door,
    cozy::home::ShopBell,
    cozy::home::Coins,
    cozy::garden::Dig,
    cozy::garden::WateringCan,
    cozy::garden::Harvest,
    cozy::garden::Rustle,
    cozy::fishing::FishingCast,
    cozy::fishing::Reel,
    cozy::fishing::Bobber,
    cozy::fishing::FishSplash,
    cozy::mill::Windmill,
    cozy::mill::WaterWheel,
    cozy::mill::Cart,
    cozy::pets::DogBark,
    cozy::pets::DogWhine,
    cozy::pets::DogPant,
    cozy::pets::DogGrowl,
    cozy::pets::CatMeow,
    cozy::pets::CatPurr,
    cozy::pets::CatHiss,
    cozy::farm::Rooster,
    cozy::farm::CowMoo,
    cozy::farm::SheepBleat,
    cozy::farm::GoatBleat,
    cozy::farm::PigGrunt,
    cozy::farm::DuckQuack,
    cozy::farm::ChickenFlock,
    cozy::farm::HerdGen,
    animal_calls::AnimalCall,
);
