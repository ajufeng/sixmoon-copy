//! The F1 menu's and the launcher's Cheats tab: its pages and rows, what each is set to, what was
//! asked for and what came of it; and what keeps achievements honest about them.
//!
//! The tab is GHST Trainer's menu (yrndeen/ghst-trainer, GPL-3.0-or-later: its menu crate's
//! `src/tree.rs`), page for page: Player, Character, Weapons, Vehicle, Teleport and World, with their
//! sub-pages. Its rows that GHST itself dims in this game (vehicle colours, neon, wheels: no
//! native sets them) and its menu settings and hotkeys are left out.
//!
//! The tab starts locked: one row, "Turn cheats on", which says first that the save written after
//! it never gives achievements again. Turned on (or a cheat switched on in the launcher, which
//! starts the game with `SIXMOON_CHEATS`), achievements stop for the run, and every save written
//! in it is marked: loading a marked save stops them again in a later run. So does loading a save
//! this PC's sixmoon never wrote (one downloaded or copied in): an achievement is the player's own
//! only on a save they played themselves.
//!
//! The cheats themselves are done by the title's own code on its thread (`sixmoon_hle::cheats`):
//! this module is only what the menu and that runner share. The vehicles, weapons and characters
//! listed come from `trainer-lists.txt` beside the settings, never from here (game names stay out
//! of the repository): without it those pages say so.
//!
//! The marks are digests of each save slot's data as written (`save-marks.txt`, beside the
//! settings and in Documents\sixmoon saves, like the achievements): never the save itself.
//! The first run that keeps marks takes the saves already there as the player's own.

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// A text in the menu's three languages: Portuguese (Brazil), English, Spanish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tx(pub &'static str, pub &'static str, pub &'static str);

impl Tx {
    /// `lang`: 0 Portuguese, 1 English, 2 Spanish.
    pub fn get(&self, lang: usize) -> &'static str {
        match lang {
            0 => self.0,
            2 => self.2,
            _ => self.1,
        }
    }
}

/// A page of the tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Main,
    Active,
    Player,
    Attributes,
    Money,
    Weapons,
    Character,
    Vehicle,
    VehicleMore,
    Cars,
    Boats,
    Aircraft,
    Teleport,
    World,
    Weather,
    Time,
    Info,
}

impl Page {
    pub fn title(self) -> Tx {
        match self {
            Page::Main => Tx("CHEATS", "CHEATS", "TRUCOS"),
            Page::Active => Tx("ATIVOS", "ON NOW", "ACTIVOS"),
            Page::Player => Tx("JOGADOR", "PLAYER", "JUGADOR"),
            Page::Attributes => Tx("ATRIBUTOS", "ATTRIBUTES", "ATRIBUTOS"),
            Page::Money => Tx("DINHEIRO", "MONEY", "DINERO"),
            Page::Weapons => Tx("ARMAS", "WEAPONS", "ARMAS"),
            Page::Character => Tx("PERSONAGEM", "CHARACTER", "PERSONAJE"),
            Page::Vehicle => Tx("VEÍCULO", "VEHICLE", "VEHÍCULO"),
            Page::VehicleMore => Tx("MAIS DO VEÍCULO", "MORE VEHICLE", "MÁS DEL VEHÍCULO"),
            Page::Cars => Tx("CARROS E MOTOS", "CARS AND BIKES", "COCHES Y MOTOS"),
            Page::Boats => Tx("BARCOS", "BOATS", "BARCOS"),
            Page::Aircraft => Tx("AVIÕES E HELICÓPTEROS", "PLANES AND HELICOPTERS", "AVIONES Y HELICÓPTEROS"),
            Page::Teleport => Tx("TELEPORTE", "TELEPORT", "TELETRANSPORTE"),
            Page::World => Tx("MUNDO", "WORLD", "MUNDO"),
            Page::Weather => Tx("CLIMA", "WEATHER", "CLIMA"),
            Page::Time => Tx("HORA", "TIME", "HORA"),
            Page::Info => Tx("INFORMAÇÕES", "INFO", "INFORMACIÓN"),
        }
    }
}

/// What a row is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Switched on and off; kept on by the runner while on.
    Toggle,
    /// Done once.
    Action,
    /// A number changed with Left and Right, given to the game at each change (and on Enter).
    Number { min: f32, max: f32, step: f32, default: f32, unit: &'static str },
    /// One of a few, changed with Left and Right, given to the game at each change.
    Choice { labels: &'static [Tx], default: usize },
    /// Opens a page.
    Go(Page),
}

/// A row of the tab.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    /// Its name in `SIXMOON_CHEATS` and the runner's.
    pub id: &'static str,
    pub page: Page,
    pub kind: Kind,
    pub name: Tx,
    pub about: Tx,
}

const fn toggle(id: &'static str, page: Page, name: Tx, about: Tx) -> Row {
    Row { id, page, kind: Kind::Toggle, name, about }
}
const fn action(id: &'static str, page: Page, name: Tx, about: Tx) -> Row {
    Row { id, page, kind: Kind::Action, name, about }
}
const fn go(id: &'static str, page: Page, to: Page, name: Tx, about: Tx) -> Row {
    Row { id, page, kind: Kind::Go(to), name, about }
}
#[allow(clippy::too_many_arguments)]
const fn num(id: &'static str, page: Page, min: f32, max: f32, step: f32, default: f32, unit: &'static str, name: Tx, about: Tx) -> Row {
    Row { id, page, kind: Kind::Number { min, max, step, default, unit }, name, about }
}
const fn choice(id: &'static str, page: Page, labels: &'static [Tx], default: usize, name: Tx, about: Tx) -> Row {
    Row { id, page, kind: Kind::Choice { labels, default }, name, about }
}

pub const RELATIONSHIP: [Tx; 5] = [
    Tx("Deixar com a história", "Leave it to the story", "Dejarlo a la historia"),
    Tx("1 de 4", "1 of 4", "1 de 4"),
    Tx("2 de 4", "2 of 4", "2 de 4"),
    Tx("3 de 4", "3 of 4", "3 de 4"),
    Tx("4 de 4", "4 of 4", "4 de 4"),
];
pub const CRIMINAL: [Tx; 5] = [
    Tx("Deixar com a história", "Leave it to the story", "Dejarlo a la historia"),
    Tx("Psicopata", "Psycho", "Psicópata"),
    Tx("Violento", "Violent", "Violento"),
    Tx("Durão", "Hardened", "Curtido"),
    Tx("Profissional", "Professional", "Profesional"),
];
pub const GRAVITY: [Tx; 4] = [
    Tx("Normal", "Normal", "Normal"),
    Tx("Baixa", "Low", "Baja"),
    Tx("Muito baixa", "Very low", "Muy baja"),
    Tx("Nenhuma", "None", "Ninguna"),
];
pub const LIGHTS: [Tx; 3] = [
    Tx("Normal", "Normal", "Normal"),
    Tx("Sempre ligados", "Always on", "Siempre encendidas"),
    Tx("Desligados", "Off", "Apagadas"),
];
pub const GIVE_TO: [Tx; 2] = [Tx("Na mão", "In your hands", "En la mano"), Tx("No chão", "On the ground", "En el suelo")];
pub const MONEY: [Tx; 4] = [
    Tx("$10.000", "$10,000", "$10.000"),
    Tx("$100.000", "$100,000", "$100.000"),
    Tx("$1.000.000", "$1,000,000", "$1.000.000"),
    Tx("$10.000.000", "$10,000,000", "$10.000.000"),
];
/// What each of [`MONEY`] adds.
pub const MONEY_AMOUNTS: [i64; 4] = [10_000, 100_000, 1_000_000, 10_000_000];
pub const WEATHER: [Tx; 19] = [
    Tx("Ensolarado", "Sunny", "Soleado"),
    Tx("Céu limpo", "Clear", "Despejado"),
    Tx("Neblina leve", "Misty", "Neblina ligera"),
    Tx("Nevoeiro", "Fog", "Niebla"),
    Tx("Nuvens", "Clouds", "Nubes"),
    Tx("Nublado", "Overcast", "Cubierto"),
    Tx("Muito nublado", "Dark overcast", "Muy cubierto"),
    Tx("Garoa", "Drizzle", "Llovizna"),
    Tx("Pancada de chuva", "Shower", "Chubasco"),
    Tx("Chuva", "Rain", "Lluvia"),
    Tx("Trovões", "Thunder", "Truenos"),
    Tx("Tempestade", "Thunderstorm", "Tormenta"),
    Tx("Furacão", "Hurricane", "Huracán"),
    Tx("Granizo", "Hail", "Granizo"),
    Tx("Tempestade de areia", "Sandstorm", "Tormenta de arena"),
    Tx("Muito ensolarado", "Extra sunny", "Muy soleado"),
    Tx("Nebuloso", "Foggy", "Brumoso"),
    Tx("Poluição", "Smog", "Contaminación"),
    Tx("Ventania", "Windy", "Ventoso"),
];
/// The weather types of [`WEATHER`] by the title's hash of their names (GHST's `WEATHERS`, after
/// VIper's `WEATHER_NAMES`); the last four are the earlier games' and may not be in this one.
pub const WEATHER_HASHES: [u32; 19] = [
    0x614A_1F91, 0x36A8_3D84, 0x5974_E8E5, 0xD61B_DE01, 0x30FD_AF5C, 0xBB89_8D2D, 0x19D4_F1D9, 0x995C_7F44, 0xE726_79D5, 0x54A6_9840,
    0xB677_829F, 0x7C1C_4A13, 0x320D_0951, 0x75A9_E268, 0xB17F_6111, 0x97AA_0A79, 0xAE73_7644, 0x10DC_F4B5, 0x7877_710D,
];

use Page::*;

/// Every row, page by page. The ids of the first version's cheats are kept (the launcher's
/// `SIXMOON_CHEATS` names them).
pub const ROWS: &[Row] = &[
    // ---- the tab's first page ----
    action("enable", Main, Tx("Ativar cheats", "Turn cheats on", "Activar trucos"), Tx("Libera todos os cheats desta aba. ATENÇÃO: as conquistas ficam desligadas até fechar o jogo, e o save que você gravar depois fica sem conquistas PARA SEMPRE. Aperte duas vezes para confirmar.", "Unlocks every cheat of this tab. WARNING: achievements stay off until the game closes, and the save you write after it never gives achievements again. Press twice to confirm.", "Desbloquea todos los trucos de esta pestaña. ATENCIÓN: los logros quedan desactivados hasta cerrar el juego, y la partida que guardes después ya no da logros NUNCA. Pulsa dos veces para confirmar.")),
    go("go_active", Main, Active, Tx("Ativos", "On now", "Activos"), Tx("Os cheats ligados agora: Enter desliga um, ou todos de uma vez.", "The cheats on now: Enter switches one off, or all at once.", "Los trucos activados ahora: Enter apaga uno, o todos a la vez.")),
    action("all_off", Active, Tx("Desligar todos", "Switch all off", "Apagar todos"), Tx("Desliga todos os cheats ligados de uma vez.", "Switches every cheat that is on off at once.", "Apaga todos los trucos activados a la vez.")),
    go("go_player", Main, Player, Tx("Jogador", "Player", "Jugador"), Tx("Vida, armadura, procurado, poderes e dinheiro.", "Health, armour, wanted level, powers and money.", "Vida, armadura, búsqueda, poderes y dinero.")),
    go("go_character", Main, Character, Tx("Personagem", "Character", "Personaje"), Tx("Jogue com qualquer pessoa do jogo.", "Play as anyone in the game.", "Juega con cualquier persona del juego.")),
    go("go_weapons", Main, Weapons, Tx("Armas", "Weapons", "Armas"), Tx("Pegue qualquer arma do jogo.", "Get any weapon in the game.", "Coge cualquier arma del juego.")),
    go("go_vehicle", Main, Vehicle, Tx("Veículo", "Vehicle", "Vehículo"), Tx("O veículo em que você está, e criar carros, barcos e aviões.", "The vehicle you are in, and spawning cars, boats and planes.", "El vehículo en el que estás, y crear coches, barcos y aviones.")),
    go("go_teleport", Main, Teleport, Tx("Teleporte", "Teleport", "Teletransporte"), Tx("Ir para o ponto do mapa, guardar lugares e voltar a eles.", "Go to the map's waypoint, save places and go back to them.", "Ir al punto del mapa, guardar lugares y volver a ellos.")),
    go("go_world", Main, World, Tx("Mundo", "World", "Mundo"), Tx("Hora, clima, trânsito, pessoas e missões.", "Time, weather, traffic, people and missions.", "Hora, clima, tráfico, gente y misiones.")),
    // ---- Player ----
    action("heal", Player, Tx("Curar", "Heal", "Curar"), Tx("Enche a vida e as barras do personagem uma vez.", "Fills health and the character's bars once.", "Llena la vida y las barras del personaje una vez.")),
    toggle("god", Player, Tx("Modo deus", "God mode", "Modo dios"), Tx("Você não perde vida com nada.", "You take no damage from anything.", "No pierdes vida con nada.")),
    toggle("ammo", Player, Tx("Munição infinita", "Infinite ammo", "Munición infinita"), Tx("A arma nunca precisa recarregar.", "Your weapon never needs reloading.", "El arma nunca necesita recargar.")),
    toggle("stamina", Player, Tx("Fôlego infinito", "Infinite stamina", "Aguante infinito"), Tx("Corre e nada sem cansar.", "Sprint and swim without tiring.", "Corre y nada sin cansarte.")),
    toggle("fast_run", Player, Tx("Correr rápido", "Fast run", "Correr rápido"), Tx("Corre mais rápido a pé.", "Runs faster on foot.", "Corre más rápido a pie.")),
    toggle("proof_bullet", Player, Tx("À prova de bala", "Bulletproof", "Antibalas"), Tx("Tiro não machuca você.", "Guns don't hurt you.", "Los disparos no te hacen daño.")),
    toggle("proof_fire", Player, Tx("À prova de fogo", "Fireproof", "Ignífugo"), Tx("Fogo não machuca você.", "Fire doesn't hurt you.", "El fuego no te hace daño.")),
    toggle("proof_explosion", Player, Tx("À prova de explosão", "Explosion-proof", "Antiexplosiones"), Tx("Explosão não machuca você.", "Explosions don't hurt you.", "Las explosiones no te hacen daño.")),
    toggle("proof_fall", Player, Tx("Sem dano de queda", "No fall damage", "Sin daño por caída"), Tx("Cair não machuca você.", "Falls don't hurt you.", "Las caídas no te hacen daño.")),
    toggle("no_ragdoll", Player, Tx("Não cair (sem ragdoll)", "Never fall (no ragdoll)", "No caer (sin ragdoll)"), Tx("O personagem não cai nem desaba com batidas e empurrões.", "The character does not fall or go limp from hits and shoves.", "El personaje no cae ni se desploma con golpes y empujones.")),
    toggle("vitals", Player, Tx("Barras sempre cheias", "Bars always full", "Barras siempre llenas"), Tx("Enche o tempo todo o Foco de combate, o fôlego, a vida e as outras barras.", "Keeps Combat Focus, stamina, health and the other bars full all the time.", "Llena todo el tiempo el Foco de combate, el aguante, la vida y las otras barras.")),
    toggle("focus", Player, Tx("Foco infinito", "Infinite focus", "Foco infinito"), Tx("Enche só a barra do Foco de combate, o tempo todo. Se outra barra encher no lugar dela, troque a Barra do foco logo abaixo.", "Keeps only the Combat Focus bar full, all the time. If another bar fills instead, change the Focus bar right below.", "Llena solo la barra del Foco de combate, todo el tiempo. Si se llena otra barra en su lugar, cambia la Barra del foco justo debajo.")),
    num("focus_bar", Player, 1.0, 6.0, 1.0, 3.0, "", Tx("Barra do foco", "Focus bar", "Barra del foco"), Tx("Qual das 6 barras do jogo o Foco infinito enche (1 a 6).", "Which of the game's 6 bars Infinite focus fills (1 to 6).", "Cuál de las 6 barras del juego llena el Foco infinito (1 a 6).")),
    action("armour", Player, Tx("Encher vida e armadura", "Refill health and armour", "Llenar vida y armadura"), Tx("Todas as barras (vida, fôlego, armadura) no máximo, uma vez.", "Every bar (health, stamina, armour) to its most, once.", "Todas las barras (vida, aguante, armadura) al máximo, una vez.")),
    num("wanted", Player, 0.0, 6.0, 1.0, 0.0, "", Tx("Nível de procurado", "Wanted level", "Nivel de búsqueda"), Tx("Escolha de 0 a 6 estrelas; vale na hora.", "Pick 0 to 6 stars; applies at once.", "Elige de 0 a 6 estrellas; vale al momento.")),
    action("clear_wanted", Player, Tx("Tirar procurado", "Clear wanted level", "Quitar búsqueda"), Tx("Some com as estrelas de procurado agora.", "Removes the wanted stars now.", "Quita las estrellas de búsqueda ahora.")),
    // (Its key stays `clear_reports`: what it did before, cancelling the police reports, was only
    // the police radio's audio; 1.3.10 makes it "Police forget you", an experiment.)
    action("clear_reports", Player, Tx("Polícia esquece você (teste)", "Police forget you (test)", "La policía te olvida (prueba)"), Tx("Experimental: tira você das listas de crime do jogo e zera o procurado, pra polícia esquecer sua aparência e sua roupa. Diga no Discord se funcionou.", "Experimental: takes you off the game's crime lists and clears the wanted level, so the police forget your looks and clothes. Say on the Discord whether it worked.", "Experimental: te saca de las listas de crímenes del juego y borra la búsqueda, para que la policía olvide tu aspecto y tu ropa. Di en el Discord si funcionó.")),
    action("wanted_up", Player, Tx("Mais uma estrela", "One more star", "Una estrella más"), Tx("Sobe uma estrela de procurado.", "Raises the wanted level by one star.", "Sube una estrella de búsqueda.")),
    toggle("never_wanted", Player, Tx("Nunca procurado", "Never wanted", "Nunca buscado"), Tx("A polícia nunca vem atrás de você: as estrelas ficam em zero.", "The police never come after you: the stars stay at zero.", "La policía nunca te persigue: las estrellas quedan en cero.")),
    toggle("invisible", Player, Tx("Invisível", "Invisible", "Invisible"), Tx("Ninguém vê você (você também some da tela).", "Nobody sees you (you vanish from the picture too).", "Nadie te ve (tú también desapareces).")),
    toggle("police_ignore", Player, Tx("Polícia ignora você", "Police ignore you", "La policía te ignora"), Tx("A polícia não reage ao que você faz.", "The police do not react to what you do.", "La policía no reacciona a lo que haces.")),
    toggle("everyone_ignore", Player, Tx("Todos ignoram você", "Everyone ignores you", "Todos te ignoran"), Tx("Ninguém reage ao que você faz.", "Nobody reacts to what you do.", "Nadie reacciona a lo que haces.")),
    toggle("super_jump", Player, Tx("Super pulo", "Super jump", "Supersalto"), Tx("Cada pulo joga você alto e longe.", "Jumps throw you high and far.", "Cada salto te lanza alto y lejos.")),
    toggle("noclip", Player, Tx("Voar e atravessar tudo", "Noclip (fly through anything)", "Volar y atravesar todo"), Tx("W e S andam para onde a câmera olha, A e D vão para os lados, Shift sobe, Ctrl desce, Espaço vai mais rápido.", "W and S move along the view, A and D to the sides, Shift goes up, Ctrl down, Space faster.", "W y S van hacia donde mira la cámara, A y D a los lados, Shift sube, Ctrl baja, Espacio va más rápido.")),
    toggle("freeze", Player, Tx("Ficar preso no lugar", "Freeze in place", "Quedarse quieto"), Tx("Nada consegue mover você.", "You cannot be moved.", "Nada puede moverte.")),
    toggle("breath", Player, Tx("Fôlego infinito na água", "Endless breath underwater", "Aliento infinito bajo el agua"), Tx("Fica embaixo da água o quanto quiser.", "Stay underwater as long as you like.", "Quédate bajo el agua lo que quieras.")),
    toggle("explosive", Player, Tx("Balas explosivas", "Explosive bullets", "Balas explosivas"), Tx("O que você acerta explode.", "What you shoot at blows up.", "Lo que disparas explota.")),
    toggle("one_shot", Player, Tx("Mata com um tiro", "One-shot kills", "Mata de un disparo"), Tx("Quem você acerta cai na hora.", "People you shoot go down at once.", "A quien disparas cae al momento.")),
    choice("relationship", Player, &RELATIONSHIP, 0, Tx("Relacionamento", "Relationship", "Relación"), Tx("Prende o nível do relacionamento de Jason e Lucia (1 a 4), ou deixa a história decidir.", "Pins Jason and Lucia's relationship (1 to 4), or leaves it to the story.", "Fija el nivel de la relación de Jason y Lucía (1 a 4), o lo deja a la historia.")),
    choice("criminal", Player, &CRIMINAL, 0, Tx("Perfil criminoso", "Criminal profile", "Perfil criminal"), Tx("Prende o perfil criminoso de Jason e Lucia, ou deixa a história decidir.", "Pins Jason and Lucia's criminal profile, or leaves it to the story.", "Fija el perfil criminal de Jason y Lucía, o lo deja a la historia.")),
    go("go_attributes", Player, Attributes, Tx("Atributos", "Attributes", "Atributos"), Tx("Os níveis de vida, fôlego, luta e foco de Lucia e Jason.", "Lucia's and Jason's health, stamina, melee and focus ranks.", "Los niveles de vida, aguante, combate y foco de Lucía y Jason.")),
    go("go_money", Player, Money, Tx("Dinheiro", "Money", "Dinero"), Tx("Adicionar dinheiro (faça uma cópia do save antes).", "Add money (back up your save first).", "Añadir dinero (haz una copia de la partida antes).")),
    // ---- Player > Attributes ----
    num("attr_lucia_health", Attributes, 0.0, 100.0, 5.0, 100.0, "", Tx("Lucia: vida", "Lucia: health", "Lucía: vida"), Tx("Nível de 0 a 100; Enter dá o número mostrado.", "Rank 0 to 100; Enter gives the number shown.", "Nivel de 0 a 100; Enter da el número mostrado.")),
    num("attr_lucia_stamina", Attributes, 0.0, 100.0, 5.0, 100.0, "", Tx("Lucia: fôlego", "Lucia: stamina", "Lucía: aguante"), Tx("Nível de 0 a 100; Enter dá o número mostrado.", "Rank 0 to 100; Enter gives the number shown.", "Nivel de 0 a 100; Enter da el número mostrado.")),
    num("attr_lucia_melee", Attributes, 0.0, 100.0, 5.0, 100.0, "", Tx("Lucia: luta", "Lucia: melee", "Lucía: combate"), Tx("Nível de 0 a 100; Enter dá o número mostrado.", "Rank 0 to 100; Enter gives the number shown.", "Nivel de 0 a 100; Enter da el número mostrado.")),
    num("attr_lucia_focus", Attributes, 0.0, 100.0, 5.0, 100.0, "", Tx("Lucia: foco", "Lucia: focus", "Lucía: foco"), Tx("Nível de 0 a 100; Enter dá o número mostrado.", "Rank 0 to 100; Enter gives the number shown.", "Nivel de 0 a 100; Enter da el número mostrado.")),
    num("attr_jason_health", Attributes, 0.0, 100.0, 5.0, 100.0, "", Tx("Jason: vida", "Jason: health", "Jason: vida"), Tx("Nível de 0 a 100; Enter dá o número mostrado.", "Rank 0 to 100; Enter gives the number shown.", "Nivel de 0 a 100; Enter da el número mostrado.")),
    num("attr_jason_stamina", Attributes, 0.0, 100.0, 5.0, 100.0, "", Tx("Jason: fôlego", "Jason: stamina", "Jason: aguante"), Tx("Nível de 0 a 100; Enter dá o número mostrado.", "Rank 0 to 100; Enter gives the number shown.", "Nivel de 0 a 100; Enter da el número mostrado.")),
    num("attr_jason_melee", Attributes, 0.0, 100.0, 5.0, 100.0, "", Tx("Jason: luta", "Jason: melee", "Jason: combate"), Tx("Nível de 0 a 100; Enter dá o número mostrado.", "Rank 0 to 100; Enter gives the number shown.", "Nivel de 0 a 100; Enter da el número mostrado.")),
    num("attr_jason_focus", Attributes, 0.0, 100.0, 5.0, 100.0, "", Tx("Jason: foco", "Jason: focus", "Jason: foco"), Tx("Nível de 0 a 100; Enter dá o número mostrado.", "Rank 0 to 100; Enter gives the number shown.", "Nivel de 0 a 100; Enter da el número mostrado.")),
    // ---- Player > Money ----
    choice("money_amount", Money, &MONEY, 0, Tx("Quanto", "Amount", "Cuánto"), Tx("Quanto as linhas de baixo adicionam.", "How much the rows below add.", "Cuánto añaden las filas de abajo.")),
    action("money_add", Money, Tx("Adicionar dinheiro", "Add money", "Añadir dinero"), Tx("Pela recompensa do próprio jogo, até o limite dele de $20.000 na mão. Só no modo história.", "Through the game's own reward, up to its $20,000 cash limit. Story mode only.", "Por la recompensa del propio juego, hasta su límite de $20.000 en mano. Solo en modo historia.")),
    action("money_set", Money, Tx("Pôr dinheiro acima de $20.000", "Set cash past $20,000", "Poner dinero por encima de $20.000"), Tx("FAÇA UMA CÓPIA DO SAVE ANTES. Escreve o dinheiro direto (até $2.000.000). O jogo pode voltar o valor; ainda não foi testado no jogo.", "BACK UP YOUR SAVE FIRST. Writes the cash itself (up to $2,000,000). The game may reset it; not tried in game yet.", "HAZ UNA COPIA DE LA PARTIDA ANTES. Escribe el dinero directamente (hasta $2.000.000). El juego puede devolver el valor; aún no se probó en el juego.")),
    // ---- Weapons (the weapon list follows) ----
    choice("give_to", Weapons, &GIVE_TO, 0, Tx("Entregar", "Give to", "Entregar"), Tx("Na mão: a arma vai para o seu inventário. No chão: ela cai nos seus pés para você pegar.", "In your hands: the weapon goes into your inventory. On the ground: it drops at your feet to pick up.", "En la mano: el arma va a tu inventario. En el suelo: cae a tus pies para cogerla.")),
    action("weapons_kit", Weapons, Tx("Kit de armas", "Weapon kit", "Kit de armas"), Tx("Uma pistola, um fuzil, uma escopeta e uma submetralhadora, com munição.", "A pistol, a rifle, a shotgun and an SMG, with ammo.", "Una pistola, un fusil, una escopeta y un subfusil, con munición.")),
    action("weapons_basic", Weapons, Tx("Conjunto: básicas", "Set: basic", "Conjunto: básicas"), Tx("O conjunto de armas básicas do próprio jogo.", "The game's own basic weapon set.", "El conjunto de armas básicas del propio juego.")),
    action("weapons_gunslinger", Weapons, Tx("Conjunto: pistoleiro", "Set: gunslinger", "Conjunto: pistolero"), Tx("O conjunto de armas de pistoleiro do próprio jogo.", "The game's own gunslinger weapon set.", "El conjunto de armas de pistolero del propio juego.")),
    action("weapons_heavy", Weapons, Tx("Conjunto: pesadas", "Set: heavy", "Conjunto: pesadas"), Tx("O conjunto de armas pesadas do próprio jogo.", "The game's own heavy weapon set.", "El conjunto de armas pesadas del propio juego.")),
    action("weapons_stealth", Weapons, Tx("Conjunto: furtivas", "Set: stealth", "Conjunto: sigilo"), Tx("O conjunto de armas furtivas do próprio jogo.", "The game's own stealth weapon set.", "El conjunto de armas de sigilo del propio juego.")),
    action("weapon_suppressed", Weapons, Tx("Arma com silenciador", "Suppressed weapon", "Arma con silenciador"), Tx("A pistola com silenciador que o próprio jogo dá numa missão. Vem com as listas dos cheats (launcher, aba Cheats).", "The suppressed pistol the game itself gives in a mission. Comes with the cheats' lists (launcher, Cheats page).", "La pistola con silenciador que el propio juego da en una misión. Viene con las listas de los trucos (launcher, página Trucos).")),
    // ---- Character (the people follow) ----
    action("ped_yourself", Character, Tx("Você mesmo", "Yourself", "Tú mismo"), Tx("Volta para o seu personagem de antes da primeira troca.", "Back to your own character from before the first swap.", "Vuelve a tu personaje de antes del primer cambio.")),
    // ---- Vehicle ----
    action("repair", Vehicle, Tx("Consertar e limpar", "Repair and clean", "Reparar y limpiar"), Tx("Conserta e limpa o veículo em que você está.", "Repairs and cleans the vehicle you are in.", "Repara y limpia el vehículo en el que estás.")),
    action("flip", Vehicle, Tx("Desvirar", "Flip upright", "Enderezar"), Tx("Põe o veículo em pé de novo, virado para o mesmo lado.", "Puts the vehicle back on its wheels, facing the same way.", "Pone el vehículo de pie otra vez, mirando al mismo lado.")),
    action("boost", Vehicle, Tx("Turbo", "Boost", "Turbo"), Tx("Dá um empurrão forte para frente no veículo.", "Gives the vehicle a strong push forward.", "Da un empujón fuerte hacia adelante al vehículo.")),
    toggle("vehicle_god", Vehicle, Tx("Veículo invencível", "Invincible vehicle", "Vehículo invencible"), Tx("O veículo em que você está não quebra nem fura pneu.", "The vehicle you are in does not break or burst a tyre.", "El vehículo en el que estás no se rompe ni pincha.")),
    toggle("engine_off", Vehicle, Tx("Desligar o motor", "Engine off", "Apagar el motor"), Tx("Desliga o motor e ele não liga sozinho; desligue a opção para ligar de novo.", "Stops the engine and it stays off; switch this off to start it again.", "Apaga el motor y no arranca solo; desactiva esto para arrancarlo otra vez.")),
    toggle("power", Vehicle, Tx("Mais potência", "More power", "Más potencia"), Tx("Mais velocidade máxima e mais força no veículo.", "More top speed and pull for the vehicle.", "Más velocidad máxima y más fuerza para el vehículo.")),
    go("go_vehicle_more", Vehicle, VehicleMore, Tx("Mais opções do veículo", "More vehicle options", "Más opciones del vehículo"), Tx("Nitro, JUGGERNAUT, portas, faróis, pneus e mais.", "NOS, JUGGERNAUT, doors, lights, tyres and more.", "Nitro, JUGGERNAUT, puertas, faros, neumáticos y más.")),
    go("go_cars", Vehicle, Cars, Tx("Criar carro ou moto", "Spawn a car or bike", "Crear coche o moto"), Tx("Escolha um da lista e ele aparece na sua frente.", "Pick one from the list and it appears ahead of you.", "Elige uno de la lista y aparece delante de ti.")),
    go("go_boats", Vehicle, Boats, Tx("Criar barco", "Spawn a boat", "Crear barco"), Tx("Aparece na água perto de você (até 40 m); não em terra.", "Appears on water near you (within 40 m); not on land.", "Aparece en el agua cerca de ti (hasta 40 m); no en tierra.")),
    go("go_aircraft", Vehicle, Aircraft, Tx("Criar avião ou helicóptero", "Spawn a plane or helicopter", "Crear avión o helicóptero"), Tx("Aparece na sua frente.", "Appears ahead of you.", "Aparece delante de ti.")),
    // ---- Vehicle > More ----
    action("veh_fix_tyres", VehicleMore, Tx("Consertar pneus", "Fix tyres", "Reparar neumáticos"), Tx("Conserta todos os pneus furados.", "Mends every burst tyre.", "Repara todos los neumáticos pinchados.")),
    toggle("veh_tyres", VehicleMore, Tx("Pneus à prova de bala", "Bulletproof tyres", "Neumáticos antibalas"), Tx("Os pneus nunca furam.", "Tyres never burst.", "Los neumáticos nunca se pinchan.")),
    toggle("veh_autorepair", VehicleMore, Tx("Conserto automático", "Auto repair", "Reparación automática"), Tx("Mantém o veículo em que você está sempre consertado.", "Keeps the vehicle you are in fixed.", "Mantiene reparado el vehículo en el que estás.")),
    toggle("veh_invisible", VehicleMore, Tx("Veículo invisível", "Invisible vehicle", "Vehículo invisible"), Tx("Ninguém vê o veículo em que você está.", "Nobody sees the vehicle you are in.", "Nadie ve el vehículo en el que estás.")),
    toggle("veh_seatbelt", VehicleMore, Tx("Cinto de segurança", "Seatbelt", "Cinturón"), Tx("Você nunca cai da moto nem sai voando pelo vidro.", "You never fall off a bike or out through the windscreen.", "Nunca te caes de la moto ni sales por el parabrisas.")),
    action("veh_doors_open", VehicleMore, Tx("Abrir portas", "Open doors", "Abrir puertas"), Tx("Abre todas as portas.", "Opens every door.", "Abre todas las puertas.")),
    action("veh_doors_shut", VehicleMore, Tx("Fechar portas", "Shut doors", "Cerrar puertas"), Tx("Fecha todas as portas.", "Shuts every door.", "Cierra todas las puertas.")),
    action("veh_lock", VehicleMore, Tx("Trancar", "Lock", "Bloquear"), Tx("Tranca o veículo.", "Locks the vehicle.", "Bloquea el vehículo.")),
    action("veh_unlock", VehicleMore, Tx("Destrancar", "Unlock", "Desbloquear"), Tx("Destranca o veículo.", "Unlocks the vehicle.", "Desbloquea el vehículo.")),
    choice("veh_lights", VehicleMore, &LIGHTS, 0, Tx("Faróis", "Lights", "Faros"), Tx("Normais, sempre ligados ou desligados.", "Normal, always on or off.", "Normales, siempre encendidos o apagados.")),
    action("veh_windows_down", VehicleMore, Tx("Abaixar vidros", "Windows down", "Bajar ventanillas"), Tx("Abaixa todos os vidros.", "Rolls every window down.", "Baja todas las ventanillas.")),
    action("veh_windows_up", VehicleMore, Tx("Subir vidros", "Windows up", "Subir ventanillas"), Tx("Sobe todos os vidros.", "Rolls every window up.", "Sube todas las ventanillas.")),
    action("veh_jump", VehicleMore, Tx("Pulo do veículo", "Vehicle jump", "Salto del vehículo"), Tx("Joga o veículo para cima e para frente.", "Throws the vehicle up and on.", "Lanza el vehículo hacia arriba y adelante.")),
    action("veh_stop", VehicleMore, Tx("Parar na hora", "Instant stop", "Parar al instante"), Tx("Para o veículo de uma vez.", "Stops the vehicle dead.", "Para el vehículo de golpe.")),
    num("veh_power", VehicleMore, 1.0, 50.0, 1.0, 1.0, "x", Tx("Multiplicar potência", "Power multiplier", "Multiplicar potencia"), Tx("Quantas vezes a força normal do veículo (1x é a de fábrica).", "How many times the vehicle's own power (1x is stock).", "Cuántas veces la fuerza normal del vehículo (1x es la de fábrica).")),
    num("veh_speed_limit", VehicleMore, 0.0, 100.0, 5.0, 0.0, " m/s", Tx("Limite de velocidade", "Top speed limit", "Límite de velocidad"), Tx("Velocidade máxima do veículo; 0 é sem limite.", "Caps the vehicle's speed; 0 is no limit.", "Velocidad máxima del vehículo; 0 es sin límite.")),
    num("veh_dirt", VehicleMore, 0.0, 15.0, 1.0, 0.0, "", Tx("Sujeira", "Dirt", "Suciedad"), Tx("Quão sujo o veículo fica (0 limpo, 15 imundo).", "How dirty the vehicle is (0 clean, 15 filthy).", "Lo sucio que está el vehículo (0 limpio, 15 muy sucio).")),
    action("veh_enter_nearest", VehicleMore, Tx("Entrar no veículo mais perto", "Enter the nearest vehicle", "Entrar en el vehículo más cercano"), Tx("Põe você no volante do veículo mais perto (até 50 m).", "Puts you at the wheel of the closest vehicle (within 50 m).", "Te pone al volante del vehículo más cercano (hasta 50 m).")),
    action("veh_explode", VehicleMore, Tx("Explodir veículo", "Explode vehicle", "Explotar vehículo"), Tx("Explode o veículo em que você está (saia antes).", "Blows up the vehicle you are in (get out first).", "Explota el vehículo en el que estás (sal antes).")),
    toggle("nos", VehicleMore, Tx("Nitro (Shift esquerdo)", "NOS (Left Shift)", "Nitro (Shift izquierdo)"), Tx("Ligado, segure Shift esquerdo dentro de um veículo para acelerar.", "While on, hold Left Shift in a vehicle to boost.", "Activado, mantén Shift izquierdo en un vehículo para acelerar.")),
    num("nos_strength", VehicleMore, 1.0, 10.0, 1.0, 5.0, "", Tx("Força do nitro", "NOS strength", "Fuerza del nitro"), Tx("Quão forte o nitro empurra.", "How hard NOS pushes.", "Lo fuerte que empuja el nitro.")),
    toggle("juggernaut", VehicleMore, Tx("JUGGERNAUT", "JUGGERNAUT", "JUGGERNAUT"), Tx("Seu veículo não quebra e joga para longe os carros que encosta (até 8 m).", "Your vehicle takes no damage and throws the cars it meets out of the way (within 8 m).", "Tu vehículo no se rompe y aparta los coches que toca (hasta 8 m).")),
    num("juggernaut_strength", VehicleMore, 1.0, 10.0, 1.0, 5.0, "", Tx("Força do JUGGERNAUT", "JUGGERNAUT strength", "Fuerza del JUGGERNAUT"), Tx("Quão longe os outros carros vão.", "How hard other cars are thrown.", "Lo lejos que salen los otros coches.")),
    toggle("nitrous", VehicleMore, Tx("Nitro do jogo", "The game's nitrous", "Nitro del juego"), Tx("Coloca a peça de nitro do jogo no veículo e mantém cheia. Ainda não testado no jogo.", "Fits the game's nitrous part to the vehicle and keeps it full. Not tried in game yet.", "Pone la pieza de nitro del juego en el vehículo y la mantiene llena. Aún no probado en el juego.")),
    // ---- Teleport ----
    action("waypoint", Teleport, Tx("Ir para o ponto do mapa", "Go to the waypoint", "Ir al punto del mapa"), Tx("Leva você (ou o seu veículo) para o ponto marcado no mapa.", "Takes you (or your vehicle) to the waypoint on your map.", "Te lleva (o a tu vehículo) al punto marcado en el mapa.")),
    action("save_pos1", Teleport, Tx("Guardar lugar 1", "Save place 1", "Guardar lugar 1"), Tx("Lembra onde você está agora.", "Remembers where you are.", "Recuerda dónde estás ahora.")),
    action("load_pos1", Teleport, Tx("Voltar ao lugar 1", "Back to place 1", "Volver al lugar 1"), Tx("Volta para o lugar guardado.", "Back to the saved place.", "Vuelve al lugar guardado.")),
    action("save_pos2", Teleport, Tx("Guardar lugar 2", "Save place 2", "Guardar lugar 2"), Tx("Lembra onde você está agora.", "Remembers where you are.", "Recuerda dónde estás ahora.")),
    action("load_pos2", Teleport, Tx("Voltar ao lugar 2", "Back to place 2", "Volver al lugar 2"), Tx("Volta para o lugar guardado.", "Back to the saved place.", "Vuelve al lugar guardado.")),
    action("save_pos3", Teleport, Tx("Guardar lugar 3", "Save place 3", "Guardar lugar 3"), Tx("Lembra onde você está agora.", "Remembers where you are.", "Recuerda dónde estás ahora.")),
    action("load_pos3", Teleport, Tx("Voltar ao lugar 3", "Back to place 3", "Volver al lugar 3"), Tx("Volta para o lugar guardado.", "Back to the saved place.", "Vuelve al lugar guardado.")),
    action("forward", Teleport, Tx("10 m para frente", "10 m ahead", "10 m adelante"), Tx("Leva você (ou o seu veículo) 10 metros para frente.", "Takes you (or your vehicle) 10 metres ahead.", "Te lleva (o a tu vehículo) 10 metros adelante.")),
    action("forward50", Teleport, Tx("50 m para frente", "50 m ahead", "50 m adelante"), Tx("Um pulo longo para frente (o veículo vai junto).", "A long hop forward (the vehicle with you).", "Un salto largo hacia adelante (el vehículo contigo).")),
    action("up10", Teleport, Tx("10 m para cima", "10 m up", "10 m arriba"), Tx("Direto para cima.", "Straight up.", "Hacia arriba.")),
    action("down10", Teleport, Tx("10 m para baixo", "10 m down", "10 m abajo"), Tx("Direto para baixo.", "Straight down.", "Hacia abajo.")),
    action("tp_nearest_vehicle", Teleport, Tx("Veículo mais perto", "Nearest vehicle", "Vehículo más cercano"), Tx("Põe você no volante do veículo mais perto (até 50 m).", "Puts you at the wheel of the closest vehicle (within 50 m).", "Te pone al volante del vehículo más cercano (hasta 50 m).")),
    action("go_other", Teleport, Tx("Ir até o outro protagonista", "Go to the other protagonist", "Ir al otro protagonista"), Tx("Para o lado de Jason ou Lucia, quem você não está usando.", "Next to Jason or Lucia, whoever you are not.", "Al lado de Jason o Lucía, a quien no estás usando.")),
    action("bring_other", Teleport, Tx("Trazer o outro protagonista", "Bring the other protagonist", "Traer al otro protagonista"), Tx("O outro vem para o seu lado.", "The other one comes beside you.", "El otro viene a tu lado.")),
    // ---- World ----
    action("morning", World, Tx("Manhã (8h)", "Morning (8:00)", "Mañana (8:00)"), Tx("Muda a hora do jogo para 8 da manhã.", "Sets the game's clock to 8 in the morning.", "Pone el reloj del juego a las 8 de la mañana.")),
    action("noon", World, Tx("Meio-dia", "Noon", "Mediodía"), Tx("Muda a hora do jogo para meio-dia.", "Sets the game's clock to noon.", "Pone el reloj del juego al mediodía.")),
    action("evening", World, Tx("Fim de tarde (19h)", "Evening (19:00)", "Tarde (19:00)"), Tx("Muda a hora do jogo para 7 da noite.", "Sets the game's clock to 7 in the evening.", "Pone el reloj del juego a las 7 de la tarde.")),
    action("night", World, Tx("Meia-noite", "Midnight", "Medianoche"), Tx("Muda a hora do jogo para meia-noite.", "Sets the game's clock to midnight.", "Pone el reloj del juego a medianoche.")),
    action("sunrise", World, Tx("Nascer do sol (6h)", "Sunrise (6:00)", "Amanecer (6:00)"), Tx("Muda a hora do jogo para 6 da manhã.", "Sets the game's clock to 6 in the morning.", "Pone el reloj del juego a las 6 de la mañana.")),
    toggle("freeze_time", World, Tx("Parar o relógio", "Freeze time", "Parar el reloj"), Tx("A hora do jogo fica parada.", "The game's clock stands still.", "La hora del juego se queda parada.")),
    go("go_weather", World, Weather, Tx("Clima", "Weather", "Clima"), Tx("Escolha o clima.", "Pick the weather.", "Elige el clima.")),
    go("go_time", World, Time, Tx("Hora do dia", "Time of day", "Hora del día"), Tx("Qualquer hora, uma hora a mais ou a menos, a hora do PC.", "Any hour, an hour on or back, the PC's clock.", "Cualquier hora, una hora más o menos, la hora del PC.")),
    toggle("slow", World, Tx("Câmera lenta", "Slow motion", "Cámara lenta"), Tx("O jogo inteiro fica mais devagar.", "The whole game slows down.", "Todo el juego va más lento.")),
    action("clear_area", World, Tx("Limpar a área", "Clear area", "Despejar la zona"), Tx("Tira o trânsito e as pessoas perto de você.", "Removes the traffic and people around you.", "Quita el tráfico y la gente cerca de ti.")),
    action("skip_mission", World, Tx("Pular missão", "Skip mission", "Saltar misión"), Tx("Passa a missão da história em que você está. Mexe nos scripts da missão: use com cuidado.", "Passes the story mission you are in. It patches the mission's scripts: use with care.", "Pasa la misión de la historia en la que estás. Cambia los scripts de la misión: úsalo con cuidado.")),
    toggle("skip_checkpoint", World, Tx("Pular ponto de controle ao falhar", "Skip checkpoint on fail", "Saltar punto de control al fallar"), Tx("A tela de missão falhada sempre mostra Pular ponto de controle. Espera começar uma missão.", "The mission failed screen always shows Skip checkpoint. Waits for a mission.", "La pantalla de misión fallida siempre muestra Saltar punto de control. Espera a que empiece una misión.")),
    action("skip_cutscene", World, Tx("Pular cena", "Skip cutscene", "Saltar escena"), Tx("Pula a cena que está passando.", "Skips the cutscene playing now.", "Salta la escena que se está viendo.")),
    action("companion", World, Tx("Criar companheiro", "Spawn companion", "Crear acompañante"), Tx("Uma pessoa aparece na sua frente, olhando para você.", "A person appears ahead of you, facing you.", "Una persona aparece delante de ti, mirándote.")),
    action("prop", World, Tx("Criar objeto", "Spawn prop", "Crear objeto"), Tx("Um objeto aparece no chão na sua frente.", "A prop appears on the ground ahead of you.", "Un objeto aparece en el suelo delante de ti.")),
    action("look", World, Tx("O que estou olhando?", "What am I looking at?", "¿Qué estoy mirando?"), Tx("Diz o que está bem na sua frente e a que distância.", "Says what lies straight ahead of you and how far.", "Dice qué está justo delante de ti y a qué distancia.")),
    num("traffic", World, 0.0, 2.0, 0.25, 1.0, "x", Tx("Quantidade de trânsito", "Traffic density", "Cantidad de tráfico"), Tx("Quanto trânsito tem (1x é o normal do jogo).", "How much traffic (1x is the game's own).", "Cuánto tráfico hay (1x es lo normal del juego).")),
    num("peds", World, 0.0, 2.0, 0.25, 1.0, "x", Tx("Quantidade de pessoas", "Pedestrian density", "Cantidad de gente"), Tx("Quantas pessoas na rua (1x é o normal do jogo).", "How many people about (1x is the game's own).", "Cuánta gente en la calle (1x es lo normal del juego).")),
    toggle("empty_streets", World, Tx("Ruas vazias", "Empty streets", "Calles vacías"), Tx("Sem trânsito e sem ninguém na rua enquanto estiver ligado.", "No traffic and nobody about while on.", "Sin tráfico y sin nadie en la calle mientras esté activado.")),
    toggle("no_cops", World, Tx("Sem polícia patrulhando", "No random police", "Sin policía patrullando"), Tx("Nenhum carro de polícia na rua.", "No police cars on patrol.", "Ningún coche de policía patrullando.")),
    toggle("no_trains", World, Tx("Sem trens", "No trains", "Sin trenes"), Tx("Nenhum trem.", "No trains.", "Ningún tren.")),
    toggle("no_boats", World, Tx("Sem barcos", "No boats", "Sin barcos"), Tx("Nenhum barco andando por aí.", "No boats about.", "Ningún barco por ahí.")),
    toggle("peds_flee", World, Tx("Todos fogem", "Everyone flees", "Todos huyen"), Tx("Todo mundo corre de você.", "Everyone runs from you.", "Todo el mundo huye de ti.")),
    choice("gravity", World, &GRAVITY, 0, Tx("Gravidade", "Gravity", "Gravedad"), Tx("Gravidade mais leve para tudo.", "Lighter gravity for everything.", "Gravedad más ligera para todo.")),
    num("rain", World, 0.0, 1.0, 0.25, 0.0, "", Tx("Chuva", "Rain", "Lluvia"), Tx("Quão forte chove.", "How hard it rains.", "Lo fuerte que llueve.")),
    num("wind", World, 0.0, 12.0, 1.0, 0.0, " m/s", Tx("Vento", "Wind", "Viento"), Tx("A velocidade do vento.", "Wind speed.", "La velocidad del viento.")),
    action("clear_effects", World, Tx("Tirar efeitos da tela", "Clear screen effects", "Quitar efectos de pantalla"), Tx("Tira os filtros de cor da tela.", "Removes the screen filters.", "Quita los filtros de la pantalla.")),
    action("stop_shake", World, Tx("Parar a câmera tremendo", "Stop camera shake", "Parar el temblor de cámara"), Tx("A câmera para de tremer.", "Steadies the camera.", "La cámara deja de temblar.")),
    action("next_radio", World, Tx("Próxima música do rádio", "Next radio track", "Siguiente canción de la radio"), Tx("Pula a música.", "Skips the song.", "Salta la canción.")),
    go("go_info", World, Info, Tx("Informações", "Info", "Información"), Tx("Posição, velocidade, vida, procurado e quadros por segundo.", "Position, speed, health, wanted level and frames per second.", "Posición, velocidad, vida, búsqueda y fotogramas por segundo.")),
    // ---- World > Weather ----
    choice("weather", Weather, &WEATHER, 0, Tx("Clima", "Weather", "Clima"), Tx("Escolha o clima; ele fica até você apertar Natural.", "Pick the weather; it stays until Natural.", "Elige el clima; se queda hasta que pulses Natural.")),
    action("weather_natural", Weather, Tx("Natural", "Natural", "Natural"), Tx("O clima volta a mudar sozinho.", "The weather follows its own cycle again.", "El clima vuelve a cambiar solo.")),
    toggle("weather_freeze", Weather, Tx("Travar o clima", "Freeze weather", "Fijar el clima"), Tx("O clima não muda.", "The weather does not change.", "El clima no cambia.")),
    // ---- World > Time ----
    num("hour", Time, 0.0, 23.0, 1.0, 12.0, ":00", Tx("Hora", "Hour", "Hora"), Tx("Muda a hora do jogo. Não funciona em tela de carregamento.", "Sets the time of day. Not on a loading screen.", "Cambia la hora del juego. No en una pantalla de carga.")),
    action("hour_fwd", Time, Tx("Uma hora a mais", "An hour on", "Una hora más"), Tx("Adianta o relógio do jogo em uma hora.", "One hour on.", "Adelanta el reloj del juego una hora.")),
    action("hour_back", Time, Tx("Uma hora a menos", "An hour back", "Una hora menos"), Tx("Atrasa o relógio do jogo em uma hora.", "One hour back.", "Atrasa el reloj del juego una hora.")),
    toggle("clock_sync", Time, Tx("Hora do PC", "The PC's clock", "Hora del PC"), Tx("A hora do jogo segue o relógio do seu PC.", "The time of day follows the PC's clock.", "La hora del juego sigue el reloj de tu PC.")),
    // ---- World > Info ----
    action("info_position", Info, Tx("Posição", "Position", "Posición"), Tx("Onde você está (aparece na linha de baixo).", "Where you are (shown on the line below).", "Dónde estás (sale en la línea de abajo).")),
    action("info_speed", Info, Tx("Velocidade", "Speed", "Velocidad"), Tx("Quão rápido você (ou o seu veículo) está indo.", "How fast you (or your vehicle) go.", "Lo rápido que vas (tú o tu vehículo).")),
    action("info_health", Info, Tx("Vida", "Health", "Vida"), Tx("Sua vida e o máximo dela.", "Your health of its most.", "Tu vida y su máximo.")),
    action("info_wanted", Info, Tx("Procurado", "Wanted level", "Búsqueda"), Tx("Suas estrelas e o máximo agora.", "Your stars and the most now.", "Tus estrellas y el máximo ahora.")),
    action("info_fps", Info, Tx("Quadros por segundo", "Frames per second", "Fotogramas por segundo"), Tx("Quantas vezes por segundo o jogo atualiza.", "How many times a second the game updates.", "Cuántas veces por segundo se actualiza el juego.")),
];

/// The place of row `id` in [`ROWS`].
pub fn index(id: &str) -> Option<usize> {
    ROWS.iter().position(|r| r.id == id)
}

// ------------------------------------------------------------------------------ the lists ----

/// What a vehicle of the list is (its page).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Car,
    Boat,
    Air,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vehicle {
    pub class: Class,
    /// The model's name, which the spawn takes.
    pub model: String,
    /// The name the game shows.
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Weapon {
    /// The item's hash.
    pub hash: u32,
    pub group: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ped {
    /// The model's hash.
    pub hash: u64,
    pub name: String,
}

/// One of the game's loadouts that carries a suppressed weapon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loadout {
    /// The loadout's hash (joaat of its name).
    pub hash: u32,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lists {
    pub vehicles: Vec<Vehicle>,
    pub weapons: Vec<Weapon>,
    pub loadouts: Vec<Loadout>,
    pub peds: Vec<Ped>,
}

const LISTS_FILE: &str = "trainer-lists.txt";

/// `car|boat|air <tab> model <tab> name`, `weapon <tab> hash <tab> group <tab> name`,
/// `loadout <tab> hash <tab> name`, `ped <tab> hash <tab> name` lines; `#` lines and anything else
/// are skipped.
fn parse_lists(text: &str) -> Lists {
    let mut out = Lists::default();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').map(str::trim).collect();
        match f.as_slice() {
            [kind @ ("car" | "boat" | "air"), model, name] if !model.is_empty() => out.vehicles.push(Vehicle {
                class: match *kind {
                    "boat" => Class::Boat,
                    "air" => Class::Air,
                    _ => Class::Car,
                },
                model: model.to_ascii_lowercase(),
                name: (*name).to_owned(),
            }),
            ["weapon", hash, group, name] => {
                if let Ok(hash) = u32::from_str_radix(hash.trim_start_matches("0x"), 16) {
                    out.weapons.push(Weapon { hash, group: (*group).to_owned(), name: (*name).to_owned() });
                }
            }
            ["loadout", hash, name] => {
                if let Ok(hash) = u32::from_str_radix(hash.trim_start_matches("0x"), 16) {
                    out.loadouts.push(Loadout { hash, name: (*name).to_owned() });
                }
            }
            ["ped", hash, name] => {
                if let Ok(hash) = u64::from_str_radix(hash.trim_start_matches("0x"), 16) {
                    out.peds.push(Ped { hash, name: (*name).to_owned() });
                }
            }
            _ => {}
        }
    }
    out
}

fn home() -> Option<PathBuf> {
    match std::env::var_os("SIXMOON_HOME") {
        Some(h) => Some(PathBuf::from(h)),
        None => std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("sixmoon")),
    }
}

/// The vehicles, weapons and characters of this PC's `trainer-lists.txt` (empty without one).
pub fn lists() -> &'static Lists {
    static LISTS: OnceLock<Lists> = OnceLock::new();
    LISTS.get_or_init(|| {
        let Some(path) = home().map(|h| h.join(LISTS_FILE)) else { return Lists::default() };
        let lists = std::fs::read_to_string(&path).map(|t| parse_lists(&t)).unwrap_or_default();
        tracing::info!(path = %path.display(), vehicles = lists.vehicles.len(), weapons = lists.weapons.len(), characters = lists.peds.len(), "cheats: lists read");
        lists
    })
}

// ------------------------------------------------------------------------- what is shown ----

/// A line of a page: a row, or one of the lists' entries (by its place in [`lists`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Row(usize),
    Vehicle(usize),
    Weapon(usize),
    Ped(usize),
    /// The page lists what `trainer-lists.txt` holds, and this PC has none.
    NoList,
    /// The search of a page with a list: what is typed keeps the list to the names holding it.
    Search,
    /// Nothing of the list holds what is typed.
    NoMatch,
}

/// The lines of `page`: its rows, then its list. The first page holds only "Turn cheats on"
/// until cheats are on, and everything else once they are.
pub fn entries(page: Page) -> Vec<Entry> {
    let on = enabled();
    let mut out: Vec<Entry> = ROWS
        .iter()
        .enumerate()
        .filter(|(_, r)| r.page == page && (page != Main || (r.id == "enable") != on))
        .map(|(i, _)| Entry::Row(i))
        .collect();
    if page == Active {
        out.extend(ROWS.iter().enumerate().filter(|(i, r)| r.kind == Kind::Toggle && value(*i) != 0.0).map(|(i, _)| Entry::Row(i)));
        return out;
    }
    let l = lists();
    let listed = matches!(page, Weapons | Character | Cars | Boats | Aircraft);
    let typed = search();
    let holds = |name: &str, model: &str| typed.is_empty() || folded(name).contains(&typed) || folded(model).contains(&typed);
    let before = out.len();
    match page {
        Weapons => out.extend(l.weapons.iter().enumerate().filter(|(_, w)| holds(&w.name, &w.group)).map(|(i, _)| Entry::Weapon(i))),
        Character => out.extend(l.peds.iter().enumerate().filter(|(_, p)| holds(&p.name, "")).map(|(i, _)| Entry::Ped(i))),
        Cars | Boats | Aircraft => {
            let class = match page {
                Cars => Class::Car,
                Boats => Class::Boat,
                _ => Class::Air,
            };
            out.extend(l.vehicles.iter().enumerate().filter(|(_, v)| v.class == class && holds(&v.name, &v.model)).map(|(i, _)| Entry::Vehicle(i)));
        }
        _ => {}
    }
    let has_list = match page {
        Weapons => !l.weapons.is_empty(),
        Character => !l.peds.is_empty(),
        Cars | Boats | Aircraft => !l.vehicles.is_empty(),
        _ => false,
    };
    if listed && !has_list {
        out.push(Entry::NoList);
    } else if listed {
        if out.len() == before {
            out.push(Entry::NoMatch);
        }
        // The search first: the line a page with a list opens on.
        out.insert(0, Entry::Search);
    }
    out
}

/// `text` as the search compares it: lower case, without accents.
fn folded(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

/// What is typed in the search of the page shown (folded), and the letter a pad adds next.
static SEARCH: Mutex<(String, usize)> = Mutex::new((String::new(), 0));
/// The letters a pad picks from, with ◄ ►, for the search.
pub const LETTERS: &[char] = &['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't', 'u', 'v', 'w', 'x', 'y', 'z', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', ' ', '-'];
/// The most a search holds.
const SEARCH_MOST: usize = 24;

/// What is typed in the search of the page shown.
pub fn search() -> String {
    lock(&SEARCH).0.clone()
}

/// `c` typed into the search (a letter, a digit, a space or a dash; anything else is not).
pub fn search_type(c: char) -> bool {
    let c = folded(&c.to_string()).chars().next().unwrap_or(c);
    let mut s = lock(&SEARCH);
    if !LETTERS.contains(&c) || s.0.chars().count() >= SEARCH_MOST || (c == ' ' && s.0.is_empty()) {
        return false;
    }
    s.0.push(c);
    true
}

/// The pad's letter added to the search.
pub fn search_type_picked() -> bool {
    let at = lock(&SEARCH).1;
    search_type(LETTERS[at % LETTERS.len()])
}

/// The search's last letter taken away (`false`: it was empty).
pub fn search_back() -> bool {
    lock(&SEARCH).0.pop().is_some()
}

/// The search emptied (`false`: it was).
pub fn search_clear() -> bool {
    let mut s = lock(&SEARCH);
    let had = !s.0.is_empty();
    s.0.clear();
    had
}

/// The pad's letter moved by `step`.
pub fn search_pick(step: isize) {
    let mut s = lock(&SEARCH);
    s.1 = (s.1 as isize + step).rem_euclid(LETTERS.len() as isize) as usize;
}

/// The pad's letter.
pub fn search_picked() -> char {
    LETTERS[lock(&SEARCH).1 % LETTERS.len()]
}

/// Whether an entry is one of a long list's (Left and Right turn its page instead of changing it).
pub fn in_list(e: Entry) -> bool {
    matches!(e, Entry::Vehicle(_) | Entry::Weapon(_) | Entry::Ped(_))
}

/// The page shown, and the pages under it with the line picked on each.
static NAV: Mutex<(Page, Vec<(Page, usize)>)> = Mutex::new((Page::Main, Vec::new()));

/// The page the tab shows.
pub fn page() -> Page {
    lock(&NAV).0
}

/// The pages from the first to the one shown.
pub fn path() -> Vec<Page> {
    let nav = lock(&NAV);
    nav.1.iter().map(|(p, _)| *p).chain(std::iter::once(nav.0)).collect()
}

/// Opens `to` from the page shown, where line `at` was picked.
pub fn open(to: Page, at: usize) {
    search_clear();
    let mut nav = lock(&NAV);
    let from = nav.0;
    nav.1.push((from, at));
    nav.0 = to;
}

/// Back one page: the line to pick there, or `None` on the first page.
pub fn back() -> Option<usize> {
    search_clear();
    let mut nav = lock(&NAV);
    let (to, at) = nav.1.pop()?;
    nav.0 = to;
    Some(at)
}

/// Back to the first page.
pub fn home_page() {
    search_clear();
    *lock(&NAV) = (Page::Main, Vec::new());
}

// ------------------------------------------------------------------------ values and asks ----

const COUNT: usize = ROWS.len();
static VALUE: [AtomicU32; COUNT] = [const { AtomicU32::new(0) }; COUNT];
static SET: [AtomicBool; COUNT] = [const { AtomicBool::new(false) }; COUNT];
static ENABLED: AtomicBool = AtomicBool::new(false);

/// What the runner is asked to do once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// An action done, or a number or choice given (by its row).
    Row(usize),
    Vehicle(usize),
    Weapon(usize),
    Ped(usize),
}

static ASKED: Mutex<VecDeque<Ask>> = Mutex::new(VecDeque::new());
/// Anything for the runner to do: cheats on, and something switched or asked for (a cheap look).
static BUSY: AtomicBool = AtomicBool::new(false);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn default_of(row: &Row) -> f32 {
    match row.kind {
        Kind::Number { default, .. } => default,
        Kind::Choice { default, .. } => default as f32,
        _ => 0.0,
    }
}

/// Row `i`'s value: 1 or 0 for a toggle, the number, or the choice's place.
pub fn value(i: usize) -> f32 {
    from_start();
    match ROWS.get(i) {
        Some(_) if SET[i].load(Ordering::Relaxed) => f32::from_bits(VALUE[i].load(Ordering::Relaxed)),
        Some(row) => default_of(row),
        None => 0.0,
    }
}

fn store(i: usize, v: f32) {
    VALUE[i].store(v.to_bits(), Ordering::Relaxed);
    SET[i].store(true, Ordering::Relaxed);
    if kept(i) && !RESTORING.load(Ordering::Relaxed) {
        keep_on();
    }
}

/// The cheats switched on, and the Focus bar, are kept beside the settings and put back at
/// the next start (his ask, 2026-12-04: "saved when the game or the cheats close"). Put back,
/// they work only where cheats are on: on a save already marked, or once turned on.
const ON_FILE: &str = "cheats-on.txt";
static RESTORING: AtomicBool = AtomicBool::new(false);

fn kept(i: usize) -> bool {
    ROWS.get(i).is_some_and(|r| r.kind == Kind::Toggle || r.id == "focus_bar")
}

fn on_text() -> String {
    let mut out = String::from("# sixmoon: the cheats switched on (and the focus bar), put back at the next start.
");
    for (i, r) in ROWS.iter().enumerate() {
        if !kept(i) || !SET[i].load(Ordering::Relaxed) {
            continue;
        }
        let v = f32::from_bits(VALUE[i].load(Ordering::Relaxed));
        if r.kind == Kind::Toggle && v == 0.0 {
            continue;
        }
        out.push_str(&format!("{}={v}
", r.id));
    }
    out
}

/// `id=value` lines of rows that are kept; others, and bad lines, are skipped.
fn parse_on(text: &str) -> Vec<(usize, f32)> {
    text.lines()
        .filter_map(|line| {
            let (id, v) = line.split_once('=')?;
            let i = index(id.trim())?;
            let v = v.trim().parse::<f32>().ok().filter(|v| v.is_finite())?;
            kept(i).then_some((i, v))
        })
        .collect()
}

fn keep_on() {
    let Some(file) = home().map(|h| h.join(ON_FILE)) else { return };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let new = file.with_extension("txt.new");
    if std::fs::write(&new, on_text()).is_ok() {
        let _ = std::fs::rename(&new, &file);
    }
}

/// The kept cheats, put back (once, at the start).
fn put_back() {
    let Some(text) = home().and_then(|h| std::fs::read_to_string(h.join(ON_FILE)).ok()) else { return };
    let back = parse_on(&text);
    RESTORING.store(true, Ordering::Relaxed);
    for &(i, v) in &back {
        store(i, v);
    }
    RESTORING.store(false, Ordering::Relaxed);
    if back.iter().any(|&(i, v)| ROWS[i].kind == Kind::Toggle && v != 0.0) {
        BUSY.store(true, Ordering::Relaxed);
        tracing::info!(cheats = back.len(), "cheats put back from the last run (they work where cheats are on)");
    }
}

/// Whether toggle `id` is on (and cheats are).
pub fn on(id: &str) -> bool {
    enabled() && index(id).is_some_and(|i| value(i) != 0.0)
}

/// The value of number or choice `id`.
pub fn number(id: &str) -> f32 {
    index(id).map_or(0.0, value)
}

/// Whether the tab's cheats are on in this run: turned on in it, or the save played on is
/// already marked (its achievements are gone for good, so it is not asked again).
pub fn enabled() -> bool {
    from_start();
    ENABLED.load(Ordering::Relaxed) || on_marked_save()
}

/// The save played on (the slot read or written last) is marked as played with cheats or mods.
fn on_marked_save() -> bool {
    matches!(lock(&LOADED).as_ref(), Some((_, Some(Reason::MarkedSave))))
}

/// "Turn cheats on": from now on achievements are off for the run, and the saves it writes marked.
pub fn enable() {
    if !ENABLED.swap(true, Ordering::Relaxed) {
        used();
        BUSY.store(true, Ordering::Relaxed);
        tracing::info!("cheats turned on in the menu");
    }
}

/// Enter (`step` 1), Right (1) or Left (-1) on row `i`: a toggle switched, an action asked for, a
/// number or choice moved (and given). Whether something changed. Pages are opened by the menu.
pub fn press(i: usize, step: isize, enter: bool) -> bool {
    from_start();
    let Some(row) = ROWS.get(i) else { return false };
    if row.id == "enable" {
        if step > 0 {
            enable();
        }
        return step > 0;
    }
    if !enabled() {
        return false;
    }
    if row.id == "all_off" {
        if step <= 0 {
            return false;
        }
        for (j, r) in ROWS.iter().enumerate() {
            if r.kind == Kind::Toggle && value(j) != 0.0 {
                store(j, 0.0);
            }
        }
        // The runner undoes each once.
        BUSY.store(true, Ordering::Relaxed);
        tracing::info!("every cheat switched off");
        return true;
    }
    // Open because the save is marked: the first cheat used turns them on for the run, so
    // what is written after it is marked even if another slot is read later.
    enable();
    match row.kind {
        Kind::Toggle => {
            let now = value(i) == 0.0;
            store(i, if now { 1.0 } else { 0.0 });
            tracing::info!(cheat = row.id, on = now, "cheat switched");
        }
        Kind::Action if step > 0 => {
            lock(&ASKED).push_back(Ask::Row(i));
            tracing::info!(cheat = row.id, "cheat asked for");
        }
        Kind::Number { min, max, step: by, .. } => {
            let was = value(i);
            let v = if enter { was } else { (was + by * step as f32).clamp(min, max) };
            store(i, v);
            lock(&ASKED).push_back(Ask::Row(i));
            tracing::info!(cheat = row.id, value = v, "cheat number given");
        }
        Kind::Choice { labels, .. } => {
            let n = labels.len().max(1) as isize;
            let v = (value(i) as isize + if step == 0 { 1 } else { step }).rem_euclid(n);
            store(i, v as f32);
            lock(&ASKED).push_back(Ask::Row(i));
            tracing::info!(cheat = row.id, choice = v, "cheat choice given");
        }
        _ => return false,
    }
    BUSY.store(true, Ordering::Relaxed);
    true
}

/// Enter on an entry of a list: that vehicle spawned, weapon given, character played.
pub fn press_entry(e: Entry) -> bool {
    if !enabled() {
        return false;
    }
    let ask = match e {
        Entry::Row(i) => return press(i, 1, true),
        Entry::Vehicle(i) => Ask::Vehicle(i),
        Entry::Weapon(i) => Ask::Weapon(i),
        Entry::Ped(i) => Ask::Ped(i),
        Entry::NoList => {
            note(None, Note::NoList);
            return false;
        }
        Entry::Search => return search_type_picked(),
        Entry::NoMatch => return false,
    };
    enable();
    tracing::info!(?ask, "cheat asked for");
    lock(&ASKED).push_back(ask);
    BUSY.store(true, Ordering::Relaxed);
    true
}

/// Whether the runner has anything to do (cheats on and something switched or asked for).
pub fn busy() -> bool {
    from_start();
    BUSY.load(Ordering::Relaxed) && enabled()
}

/// What was asked for since the last call.
pub fn take_asked() -> Vec<Ask> {
    lock(&ASKED).drain(..).collect()
}

/// `SIXMOON_CHEATS=god,ammo,...`: the toggles the launcher turns on at the start (cheats are on
/// then, which stops achievements for the run like any other cheat).
fn from_start() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        put_back();
        let asked = std::env::var("SIXMOON_CHEATS").unwrap_or_default();
        for id in asked.split([',', ' ', ';']).map(str::trim).filter(|s| !s.is_empty()) {
            match ROWS.iter().position(|r| r.id.eq_ignore_ascii_case(id) && r.kind == Kind::Toggle) {
                Some(i) => {
                    store(i, 1.0);
                    ENABLED.store(true, Ordering::Relaxed);
                    used();
                    BUSY.store(true, Ordering::Relaxed);
                    tracing::info!(cheat = ROWS[i].id, "cheat on from the start (SIXMOON_CHEATS)");
                }
                None => tracing::warn!(id, "SIXMOON_CHEATS: no such toggle"),
            }
        }
        #[cfg(feature = "diagnostics")]
        {
            let script = std::env::var("SIXMOON_CHEATS_AT").unwrap_or_default();
            let mut at = lock(&SCRIPT);
            for entry in script.split([',', ';']).map(str::trim).filter(|s| !s.is_empty()) {
                let parsed = entry.split_once(':').and_then(|(secs, id)| Some((secs.trim().parse::<f32>().ok()?, index(id.trim())?)));
                match parsed {
                    Some(p) => at.push(p),
                    None => tracing::warn!(entry, "SIXMOON_CHEATS_AT: not <seconds>:<cheat>"),
                }
            }
            if !at.is_empty() {
                ENABLED.store(true, Ordering::Relaxed);
                used();
                BUSY.store(true, Ordering::Relaxed);
                tracing::info!(script = ?*at, "cheats scripted (SIXMOON_CHEATS_AT)");
            }
        }
    });
}

/// Diagnostics builds: `SIXMOON_CHEATS_AT=40:night,60:heal` presses those rows that many seconds
/// after the game first has a player (an unattended test of the Cheats tab).
#[cfg(feature = "diagnostics")]
static SCRIPT: Mutex<Vec<(f32, usize)>> = Mutex::new(Vec::new());

/// Whether presses are scripted and some are still to come (diagnostics builds only).
pub fn scripted() -> bool {
    from_start();
    #[cfg(feature = "diagnostics")]
    return !lock(&SCRIPT).is_empty();
    #[cfg(not(feature = "diagnostics"))]
    false
}

/// The scripted presses due `secs` after the player first appeared: toggles are switched, the
/// rest asked for (taken with [`take_asked`]).
pub fn scripted_due(secs: f32) {
    #[cfg(feature = "diagnostics")]
    {
        let due: Vec<usize> = {
            let mut at = lock(&SCRIPT);
            let (due, rest): (Vec<_>, Vec<_>) = at.drain(..).partition(|(t, _)| *t <= secs);
            *at = rest;
            due.into_iter().map(|(_, c)| c).collect()
        };
        for i in due {
            tracing::info!(cheat = ROWS[i].id, secs, "cheat pressed by the script");
            press(i, 1, true);
        }
    }
    #[cfg(not(feature = "diagnostics"))]
    let _ = secs;
}

// ------------------------------------------------------------------------------- notes ----

/// What a note is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Row(usize),
    Vehicle(usize),
    Weapon(usize),
    Ped(usize),
}

impl From<Ask> for Subject {
    fn from(a: Ask) -> Subject {
        match a {
            Ask::Row(i) => Subject::Row(i),
            Ask::Vehicle(i) => Subject::Vehicle(i),
            Ask::Weapon(i) => Subject::Weapon(i),
            Ask::Ped(i) => Subject::Ped(i),
        }
    }
}

/// What came of a cheat (the menu says it in the player's language).
#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    /// Done (an action) or switched (a toggle), on the title's side.
    Done,
    /// The title's code is being looked at (the first time, a second or so).
    Preparing,
    /// The game has no player now (a loading screen, a menu): asked again when it has.
    NoPlayer,
    /// It needs a vehicle and the player is in none.
    NoVehicle,
    /// It needs the player on foot.
    OnFoot,
    /// This build of the game has not what it calls.
    NotHere,
    /// This PC has no `trainer-lists.txt`.
    NoList,
    /// Started, finished over the next moments (a model loading, the ground under a teleport).
    Working,
    NoWaypoint,
    NothingSaved,
    NoOther,
    /// The game said no, or it did not take (why, as the log has it).
    Failed(String),
    Position([f32; 3]),
    /// Metres a second.
    Speed(f32),
    Health(i32, i32),
    Wanted(i32, i32),
    Fps(f32),
    /// What is ahead: nothing, the world, or an entity of that model; and how far.
    Look(Option<Option<u64>>, f32),
}

static NOTE: Mutex<Option<(Option<Subject>, Note, Instant)>> = Mutex::new(None);

/// What came of `what` (`None`: of all of them), for the menu's line.
pub fn note(what: Option<Subject>, n: Note) {
    tracing::info!(what = ?what, note = ?n, "cheats");
    *lock(&NOTE) = Some((what, n, Instant::now()));
}

/// The last note, while it is fresh (8 s).
pub fn last_note() -> Option<(Option<Subject>, Note)> {
    lock(&NOTE).as_ref().filter(|(_, _, at)| at.elapsed().as_secs() < 8).map(|(c, n, _)| (*c, n.clone()))
}

pub const ON_TEXT: Tx = Tx("LIGADO", "ON", "ACTIVADO");
pub const OFF_TEXT: Tx = Tx("DESLIGADO", "OFF", "DESACTIVADO");
pub const DO_TEXT: Tx = Tx("FAZER", "DO IT", "HACER");
pub const OPEN_TEXT: Tx = Tx("ABRIR", "OPEN", "ABRIR");
pub const WARNING: Tx = Tx(
    "Com os cheats ativados, as conquistas ficam desligadas até fechar o jogo, e o save gravado depois fica sem conquistas para sempre.",
    "With cheats on, achievements stay off until the game closes, and the save written after it never gives achievements again.",
    "Con los trucos activados, los logros quedan desactivados hasta cerrar el juego, y la partida guardada después ya no da logros nunca.",
);
/// Said after the first press on "Turn cheats on".
pub const CONFIRM: Tx = Tx(
    "Aperte de novo para ativar. O save gravado depois fica SEM CONQUISTAS PARA SEMPRE.",
    "Press again to turn them on. The save written after it gets NO ACHIEVEMENTS, EVER.",
    "Pulsa otra vez para activarlos. La partida guardada después se queda SIN LOGROS PARA SIEMPRE.",
);
pub const NO_LIST: Tx = Tx(
    "A lista não está neste PC. No launcher, aba Cheats, aperte Baixar.",
    "The list is not on this PC. In the launcher, Cheats page, press Download.",
    "La lista no está en este PC. En el launcher, página Trucos, pulsa Descargar.",
);

/// The name of what a note is about.
pub fn subject_name(s: Subject, lang: usize) -> String {
    let l = lists();
    match s {
        Subject::Row(i) => ROWS.get(i).map_or_else(String::new, |r| r.name.get(lang).to_owned()),
        Subject::Vehicle(i) => l.vehicles.get(i).map_or_else(String::new, |v| v.name.clone()),
        Subject::Weapon(i) => l.weapons.get(i).map_or_else(String::new, |w| w.name.clone()),
        Subject::Ped(i) => l.peds.get(i).map_or_else(String::new, |p| p.name.clone()),
    }
}

/// The last note as the menu's line, in language `lang`.
pub fn note_line(lang: usize) -> Option<String> {
    let (what, n) = last_note()?;
    let name = what.map(|s| subject_name(s, lang)).unwrap_or_default();
    let t = |t: Tx| t.get(lang).replace("{name}", &name);
    Some(match n {
        Note::Done => t(Tx("Feito: {name}.", "Done: {name}.", "Hecho: {name}.")),
        Note::Preparing => t(Tx("Preparando os cheats (só na primeira vez, um segundo)...", "Getting the cheats ready (the first time only, a second)...", "Preparando los trucos (solo la primera vez, un segundo)...")),
        Note::NoPlayer => t(Tx("Sem personagem agora (tela de carregar ou menu): tento de novo quando tiver.", "No character now (a loading screen or a menu): tried again when there is one.", "Sin personaje ahora (pantalla de carga o menú): se intenta otra vez cuando haya.")),
        Note::NoVehicle => t(Tx("{name}: entre num veículo primeiro.", "{name}: get in a vehicle first.", "{name}: sube a un vehículo primero.")),
        Note::OnFoot => t(Tx("{name}: saia do veículo primeiro.", "{name}: get out of the vehicle first.", "{name}: baja del vehículo primero.")),
        Note::NotHere => t(Tx("{name}: não funciona nesta versão do jogo.", "{name}: does not work in this build of the game.", "{name}: no funciona en esta versión del juego.")),
        Note::NoList => NO_LIST.get(lang).to_owned(),
        Note::Working => t(Tx("{name}: carregando...", "{name}: loading...", "{name}: cargando...")),
        Note::NoWaypoint => t(Tx("Marque um ponto no mapa primeiro.", "Set a waypoint on the map first.", "Marca un punto en el mapa primero.")),
        Note::NothingSaved => t(Tx("Nenhum lugar guardado aí ainda.", "Nothing saved there yet.", "Aún no hay nada guardado ahí.")),
        Note::NoOther => t(Tx("O outro protagonista não está por perto agora.", "The other protagonist is not about now.", "El otro protagonista no está cerca ahora.")),
        Note::Failed(why) => format!("{} ({why})", t(Tx("{name}: não deu certo", "{name}: it did not work", "{name}: no funcionó"))),
        Note::Position(p) => format!("X {:.1}   Y {:.1}   Z {:.1}", p[0], p[1], p[2]),
        Note::Speed(s) => format!("{:.0} km/h ({s:.1} m/s)", s * 3.6),
        Note::Health(hp, most) => format!("{} {hp} / {most}", Tx("Vida", "Health", "Vida").get(lang)),
        Note::Wanted(w, most) => format!("{} {w} / {most}", Tx("Estrelas", "Stars", "Estrellas").get(lang)),
        Note::Fps(f) => format!("{f:.0} {}", Tx("atualizações por segundo", "updates a second", "actualizaciones por segundo").get(lang)),
        Note::Look(None, _) => Tx("Nada na sua frente.", "Nothing ahead.", "Nada delante.").get(lang).to_owned(),
        Note::Look(Some(None), d) => format!("{} {d:.1} m", Tx("O chão ou um prédio, a", "The ground or a building, at", "El suelo o un edificio, a").get(lang)),
        Note::Look(Some(Some(model)), d) => {
            let who = lists().peds.iter().find(|p| p.hash == model).map_or_else(|| format!("{model:#x}"), |p| p.name.clone());
            format!("{} {who}, {d:.1} m", Tx("Na sua frente:", "Ahead:", "Delante:").get(lang))
        }
    })
}

/// What an entry says about itself, in language `lang`.
pub fn about(e: Entry, lang: usize) -> String {
    let l = lists();
    match e {
        Entry::Row(i) => ROWS.get(i).map_or_else(String::new, |r| r.about.get(lang).to_owned()),
        Entry::Vehicle(i) => {
            let Some(v) = l.vehicles.get(i) else { return String::new() };
            let t = match v.class {
                Class::Boat => Tx("Cria {name} ({model}) na água perto de você (até 40 m). ◄ ► passam a página.", "Spawns {name} ({model}) on water near you (within 40 m). ◄ ► turn the page.", "Crea {name} ({model}) en el agua cerca de ti (hasta 40 m). ◄ ► pasan la página."),
                _ => Tx("Cria {name} ({model}) na sua frente. ◄ ► passam a página.", "Spawns {name} ({model}) ahead of you. ◄ ► turn the page.", "Crea {name} ({model}) delante de ti. ◄ ► pasan la página."),
            };
            t.get(lang).replace("{name}", &v.name).replace("{model}", &v.model)
        }
        Entry::Weapon(i) => {
            let Some(w) = l.weapons.get(i) else { return String::new() };
            Tx("{group}: {name}, com munição. ◄ ► passam a página.", "{group}: {name}, with ammo. ◄ ► turn the page.", "{group}: {name}, con munición. ◄ ► pasan la página.").get(lang).replace("{group}", &w.group).replace("{name}", &w.name)
        }
        Entry::Ped(i) => {
            let Some(p) = l.peds.get(i) else { return String::new() };
            Tx("Jogar como {name}. Só a pé. ◄ ► passam a página.", "Play as {name}. On foot only. ◄ ► turn the page.", "Jugar como {name}. Solo a pie. ◄ ► pasan la página.").get(lang).replace("{name}", &p.name)
        }
        Entry::NoList => NO_LIST.get(lang).to_owned(),
        Entry::Search => Tx(
            "Digite no teclado para achar pelo nome; Backspace apaga, Esc limpa. No controle: ◄ ► escolhem a letra, A põe, X apaga.",
            "Type on the keyboard to find by name; Backspace deletes, Esc clears. On a pad: ◄ ► pick the letter, A adds it, X deletes.",
            "Escribe en el teclado para buscar por nombre; Retroceso borra, Esc limpia. Con mando: ◄ ► eligen la letra, A la pone, X borra.",
        )
        .get(lang)
        .to_owned(),
        Entry::NoMatch => Tx("Nada com esse nome. Apague letras (Backspace ou X) ou limpe (Esc).", "Nothing by that name. Delete letters (Backspace or X) or clear it (Esc).", "Nada con ese nombre. Borra letras (Retroceso o X) o límpialo (Esc).").get(lang).to_owned(),
    }
}

/// What an entry is called, in language `lang`.
pub fn name(e: Entry, lang: usize) -> String {
    match e {
        Entry::Row(i) => subject_name(Subject::Row(i), lang),
        Entry::Vehicle(i) => subject_name(Subject::Vehicle(i), lang),
        Entry::Weapon(i) => subject_name(Subject::Weapon(i), lang),
        Entry::Ped(i) => subject_name(Subject::Ped(i), lang),
        Entry::NoList => Tx("(sem lista)", "(no list)", "(sin lista)").get(lang).to_owned(),
        Entry::Search => format!("{} {}_", Tx("Pesquisar:", "Search:", "Buscar:").get(lang), search().to_uppercase()),
        Entry::NoMatch => Tx("(nada encontrado)", "(nothing found)", "(nada encontrado)").get(lang).to_owned(),
    }
}

/// What the right of an entry's line shows: its state or value, and whether it is "on".
pub fn shown_value(e: Entry, lang: usize) -> (String, bool) {
    match e {
        Entry::Search => return (format!("‹ {} ›", match search_picked() { ' ' => '␣', c => c.to_ascii_uppercase() }), false),
        Entry::NoMatch | Entry::NoList => return (String::new(), false),
        _ => {}
    }
    let Entry::Row(i) = e else { return (DO_TEXT.get(lang).to_owned(), false) };
    let Some(row) = ROWS.get(i) else { return (String::new(), false) };
    let v = value(i);
    match row.kind {
        Kind::Toggle if v != 0.0 => (ON_TEXT.get(lang).to_owned(), true),
        Kind::Toggle => (OFF_TEXT.get(lang).to_owned(), false),
        Kind::Action => (DO_TEXT.get(lang).to_owned(), false),
        Kind::Go(_) => (OPEN_TEXT.get(lang).to_owned(), false),
        Kind::Number { step, unit, .. } => {
            let digits = if step < 1.0 { 2 } else { 0 };
            (format!("‹ {v:.digits$}{unit} ›"), false)
        }
        Kind::Choice { labels, .. } => (format!("‹ {} ›", labels.get(v as usize).map_or("", |t| t.get(lang))), false),
    }
}

// ------------------------------------------------------------------ achievements and saves ----

/// Why achievements are not kept in this run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// Cheats were turned on in this run.
    Cheats,
    /// A mod was loaded in this run.
    Mods,
    /// The save loaded was played with cheats or mods.
    MarkedSave,
    /// The save loaded was not written by this PC's sixmoon (downloaded or copied in).
    NotOwnSave,
}

static USED: AtomicBool = AtomicBool::new(false);
static MODS: AtomicBool = AtomicBool::new(false);
/// The save slot read last, and what its mark says (`None`: the player's own, unmarked).
static LOADED: Mutex<Option<(String, Option<Reason>)>> = Mutex::new(None);

fn used() {
    if !USED.swap(true, Ordering::Relaxed) {
        tracing::info!("cheats are on: achievements are not kept in this run, and the saves it writes are marked");
    }
}

/// A mod DLL was loaded in this run (`sixmoon play`'s mods folder, or a mod menu beside it).
pub fn mod_loaded(name: &str) {
    MODS.store(true, Ordering::Relaxed);
    tracing::info!(name, "a mod is loaded: achievements are not kept in this run, and the saves it writes are marked");
}

/// Why achievements are not kept now, if they are not.
pub fn locked() -> Option<Reason> {
    from_start();
    if USED.load(Ordering::Relaxed) {
        return Some(Reason::Cheats);
    }
    if MODS.load(Ordering::Relaxed) {
        return Some(Reason::Mods);
    }
    lock(&LOADED).as_ref().and_then(|(_, why)| *why)
}

/// Whether a container is a save slot (the ones a mark is kept for): the title's are
/// `SARC0000`, `SARC0015` and so on; its profile and settings are not.
pub fn is_slot(name: &str) -> bool {
    name.len() > 4 && name[..4].eq_ignore_ascii_case("SARC")
}

const MARKS_FILE: &str = "save-marks.txt";

/// `o`: the player's own, played without cheats or mods. `c`: played with them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Own,
    Marked,
}

fn mark_files() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = home().map(|h| h.join(MARKS_FILE)).into_iter().collect();
    #[cfg(windows)]
    if std::env::var_os("SIXMOON_HOME").is_none()
        && let Some(docs) = crate::host::saves::folder()
    {
        out.push(docs.join(MARKS_FILE));
    }
    out
}

/// `digest\tmark` lines; a digest marked anywhere stays marked.
fn parse_marks(text: &str, into: &mut BTreeMap<String, Mark>) {
    for line in text.lines() {
        let mut f = line.split('\t');
        let (Some(digest), Some(mark)) = (f.next(), f.next()) else { continue };
        let mark = match mark.trim() {
            "c" => Mark::Marked,
            "o" => Mark::Own,
            _ => continue,
        };
        let e = into.entry(digest.trim().to_owned()).or_insert(mark);
        if mark == Mark::Marked {
            *e = Mark::Marked;
        }
    }
}

fn marks_text(marks: &BTreeMap<String, Mark>) -> String {
    let mut out = String::from("# sixmoon: digests of save slots as written (o: own, c: with cheats or mods). Not the saves.\n");
    for (d, m) in marks {
        out.push_str(&format!("{d}\t{}\n", if *m == Mark::Marked { 'c' } else { 'o' }));
    }
    out
}

struct Marks {
    map: BTreeMap<String, Mark>,
    /// No file held any mark yet: the saves read in this first run are the player's own.
    first: bool,
}

fn marks() -> &'static Mutex<Marks> {
    static MARKS: OnceLock<Mutex<Marks>> = OnceLock::new();
    MARKS.get_or_init(|| {
        let mut map = BTreeMap::new();
        let mut any = false;
        for f in mark_files() {
            if let Ok(text) = std::fs::read_to_string(&f) {
                any = true;
                parse_marks(&text, &mut map);
            }
        }
        Mutex::new(Marks { map, first: !any })
    })
}

fn keep(marks: &Marks) {
    for f in mark_files() {
        let mut map = marks.map.clone();
        if let Ok(text) = std::fs::read_to_string(&f) {
            parse_marks(&text, &mut map);
        }
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let new = f.with_extension("txt.new");
        if std::fs::write(&new, marks_text(&map)).is_ok() {
            let _ = std::fs::rename(&new, &f);
        }
    }
}

fn digest(blobs: &[(&str, &[u8])]) -> String {
    let mut h = blake3::Hasher::new();
    for (name, data) in blobs {
        h.update(&(name.len() as u64).to_le_bytes());
        h.update(name.as_bytes());
        h.update(&(data.len() as u64).to_le_bytes());
        h.update(data);
    }
    h.finalize().to_hex()[..32].to_owned()
}

/// The title read save container `name`, whose whole data is `blobs` (every blob, by name):
/// for a save slot, what its mark says decides whether achievements are kept from now on.
pub fn save_read(name: &str, blobs: &[(&str, &[u8])]) {
    if !is_slot(name) {
        return;
    }
    let d = digest(blobs);
    let mut m = lock(marks());
    let why = match m.map.get(&d) {
        Some(Mark::Own) => None,
        Some(Mark::Marked) => Some(Reason::MarkedSave),
        None if m.first => {
            m.map.insert(d.clone(), Mark::Own);
            keep(&m);
            None
        }
        None => Some(Reason::NotOwnSave),
    };
    drop(m);
    tracing::info!(slot = name, digest = %d, why = ?why, "save slot read");
    *lock(&LOADED) = Some((name.to_owned(), why));
}

/// The title wrote save container `name`, now `blobs`: a save slot is marked as played with
/// cheats or mods when achievements are not kept now, else as the player's own.
pub fn save_written(name: &str, blobs: &[(&str, &[u8])]) {
    if !is_slot(name) {
        return;
    }
    let d = digest(blobs);
    let why = locked();
    let mark = if why.is_some() { Mark::Marked } else { Mark::Own };
    let mut m = lock(marks());
    m.first = false;
    let e = m.map.entry(d.clone()).or_insert(mark);
    if mark == Mark::Marked {
        *e = Mark::Marked;
    }
    keep(&m);
    drop(m);
    tracing::info!(slot = name, digest = %d, marked = why.is_some(), "save slot written");
    // What is played on is what was just written.
    let mut loaded = lock(&LOADED);
    if loaded.as_ref().is_none_or(|(n, _)| n == name) {
        *loaded = Some((name.to_owned(), why.map(|_| Reason::MarkedSave)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_has_its_own_id_and_every_page_is_reached() {
        let mut ids: Vec<&str> = ROWS.iter().map(|r| r.id).collect();
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), before, "two rows share an id");
        // The first version's toggles keep their ids (the launcher's SIXMOON_CHEATS names them).
        for id in ["god", "ammo", "vitals", "never_wanted", "no_ragdoll", "fast_run", "invisible", "police_ignore", "everyone_ignore", "breath", "vehicle_god", "slow", "empty_streets"] {
            assert_eq!(index(id).map(|i| ROWS[i].kind), Some(Kind::Toggle), "{id}");
        }
        for page in [Active, Player, Attributes, Money, Weapons, Character, Vehicle, VehicleMore, Cars, Boats, Aircraft, Teleport, World, Weather, Time, Info] {
            assert!(ROWS.iter().any(|r| r.kind == Kind::Go(page)), "{page:?} is not opened from anywhere");
        }
        for r in ROWS {
            for t in [r.name, r.about] {
                assert!(!t.0.is_empty() && !t.1.is_empty() && !t.2.is_empty(), "{}", r.id);
            }
            if let Kind::Number { min, max, step, default, .. } = r.kind {
                assert!(min < max && step > 0.0 && (min..=max).contains(&default), "{}", r.id);
            }
            if let Kind::Choice { labels, default } = r.kind {
                assert!(default < labels.len(), "{}", r.id);
            }
        }
        assert_eq!(WEATHER.len(), WEATHER_HASHES.len());
    }

    #[test]
    fn the_cheats_kept_read_back_and_others_are_skipped() {
        let back = parse_on("# x
god=1
focus_bar=4
focus_bar=nan
money_add=500
nobody=1
broken
 vitals = 1 
");
        let at = |id| index(id).unwrap();
        assert_eq!(back, vec![(at("god"), 1.0), (at("focus_bar"), 4.0), (at("vitals"), 1.0)]);
        assert!(ROWS.iter().any(|r| r.id == "go_active" && r.page == Main && r.kind == Kind::Go(Active)));
    }

    #[test]
    fn the_on_now_page_lists_the_cheats_switched_on() {
        let i = index("breath").unwrap();
        let listed = || entries(Active).contains(&Entry::Row(i));
        assert!(!listed());
        RESTORING.store(true, Ordering::Relaxed);
        store(i, 1.0);
        assert!(listed());
        assert!(on_text().contains("breath=1
"));
        store(i, 0.0);
        RESTORING.store(false, Ordering::Relaxed);
        assert!(!listed() && !on_text().contains("breath"));
        assert_eq!(entries(Active).first().map(|e| matches!(e, Entry::Row(n) if ROWS[*n].id == "all_off")), Some(true));
    }

    #[test]
    fn the_lists_read_back_and_bad_lines_are_skipped() {
        let l = parse_lists("# x\ncar\tbuffalo\tBuffalo\nboat\tdinghy\tDinghy\nair\tjet\tJet\nweapon\t63701876\tPistol\tDuke\nweapon\tzz\tPistol\tBad\nped\tFBF1DAE41545B75D\tJason\nnonsense\n");
        assert_eq!(l.vehicles.len(), 3);
        assert_eq!(l.vehicles[1].class, Class::Boat);
        assert_eq!(l.weapons, vec![Weapon { hash: 0x6370_1876, group: "Pistol".into(), name: "Duke".into() }]);
        assert_eq!(l.peds[0].hash, 0xFBF1_DAE4_1545_B75D);
    }

    #[test]
    fn a_mark_once_made_stays_and_the_file_reads_back() {
        let mut map = BTreeMap::new();
        parse_marks("aa\to\nbb\tc\n# x\n", &mut map);
        parse_marks("aa\tc\nbb\to\nzz\t?\n", &mut map);
        assert_eq!(map.get("aa"), Some(&Mark::Marked));
        assert_eq!(map.get("bb"), Some(&Mark::Marked));
        assert!(!map.contains_key("zz"));
        let mut back = BTreeMap::new();
        parse_marks(&marks_text(&map), &mut back);
        assert_eq!(back, map);
    }

    #[test]
    fn a_digest_depends_on_names_and_data() {
        let a = digest(&[("data", b"123")]);
        assert_eq!(a, digest(&[("data", b"123")]));
        assert_ne!(a, digest(&[("data", b"124")]));
        assert_ne!(a, digest(&[("dat", b"a123")]));
        assert!(is_slot("SARC0015") && !is_slot("Player") && !is_slot("SettingsProfileSettings"));
    }

    #[test]
    fn the_tab_is_locked_until_cheats_are_turned_on_and_then_numbers_move_within_their_range() {
        // (One test: the switch is the process's.)
        let first = entries(Main);
        if !enabled() {
            assert_eq!(first, vec![Entry::Row(index("enable").unwrap())]);
            let god = index("god").unwrap();
            assert!(!press(god, 1, true), "nothing works while locked");
            assert!(!on("god"));
            press(index("enable").unwrap(), 1, true);
        }
        assert!(enabled() && locked() == Some(Reason::Cheats));
        assert!(!entries(Main).contains(&Entry::Row(index("enable").unwrap())));
        let wanted = index("wanted").unwrap();
        for _ in 0..10 {
            press(wanted, 1, false);
        }
        assert_eq!(value(wanted), 6.0);
        press(wanted, -1, false);
        assert_eq!(value(wanted), 5.0);
        let gravity = index("gravity").unwrap();
        press(gravity, -1, false);
        assert_eq!(value(gravity), 3.0, "a choice wraps");
        let god = index("god").unwrap();
        press(god, 1, true);
        assert!(on("god"));
        press(god, -1, false);
        assert!(!on("god"));
        take_asked();
        // Pages open and close in order.
        home_page();
        open(Player, 3);
        open(Attributes, 7);
        assert_eq!(path(), vec![Main, Player, Attributes]);
        assert_eq!(back(), Some(7));
        assert_eq!(back(), Some(3));
        assert_eq!(back(), None);
    }

    #[test]
    fn a_marked_save_opens_the_tab_without_turning_cheats_on_again() {
        let was = lock(&LOADED).clone();
        *lock(&LOADED) = Some(("SARC0015".into(), Some(Reason::MarkedSave)));
        assert!(enabled() && on_marked_save());
        *lock(&LOADED) = Some(("SARC0000".into(), None));
        assert!(!on_marked_save());
        assert_eq!(enabled(), ENABLED.load(Ordering::Relaxed), "an own save asks again");
        *lock(&LOADED) = Some(("SARC0001".into(), Some(Reason::NotOwnSave)));
        assert!(!on_marked_save(), "a save from elsewhere was never played with cheats here");
        *lock(&LOADED) = was;
    }

    #[test]
    fn the_search_takes_letters_and_digits_without_accents_or_case() {
        search_clear();
        assert_eq!(folded("Ônibus Çé"), "onibus ce");
        assert!(!search_type(' '), "no space first");
        for c in ['B', 'á', '1', ' ', '-'] {
            assert!(search_type(c), "{c}");
        }
        assert!(!search_type('!'));
        assert_eq!(search(), "ba1 -");
        assert!(search_back());
        assert_eq!(search(), "ba1 ");
        search_pick(-1);
        assert_eq!(search_picked(), '-');
        assert!(search_type_picked());
        assert_eq!(search(), "ba1 -");
        for _ in 0..40 {
            search_type('z');
        }
        assert_eq!(search().chars().count(), SEARCH_MOST);
        assert!(search_clear());
        assert!(!search_clear());
        assert!(!search_back());
        search_pick(1);
    }

    #[test]
    fn a_new_page_starts_with_an_empty_search() {
        home_page();
        search_type('x');
        open(Weapons, 2);
        assert_eq!(search(), "");
        search_type('y');
        assert_eq!(back(), Some(2));
        assert_eq!(search(), "");
    }
}
