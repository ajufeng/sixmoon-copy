//! The F1 settings menu, drawn in the style of the game's own menus
//! (`ui.rs`: the system's fonts over a purple panel, with alpha). F1 shows
//! and hides it while our window has the focus; Up/Down pick a setting,
//! Left/Right change it, Tab (or PageUp/PageDown) changes the tab, Enter
//! runs the line picked (save, save and restart, preload shaders, reset,
//! close), Esc closes. While it is shown the title sees no keyboard
//! (`crate::SETTINGS_MENU_OPEN`, read by the input module); a pad still works.
//!
//! Its texts come in Portuguese (Brazil), English and Spanish: the IDIOMA /
//! LANGUAGE setting (`SIXMOON_MENU_LANG`; AUTO follows Windows), which the
//! layer also answers the title with (`xpackage`'s user locale), so the game
//! and the menu change together at the next start.
//!
//! The settings are read once at start, so a change is saved at once (as well
//! as by the save lines) to the file `SIXMOON_MENU_FILE` names (the launcher
//! sets it to `sixmoon-settings.txt` and applies it at every start) and takes
//! effect at the next start; "SAVE AND RESTART" starts the launcher again
//! (`SIXMOON_MENU_PLAY`, with `SIXMOON_MENU_ARGS`) and ends this run. The
//! `SIXMOON_MENU_...` settings are the launcher's own choices (DLSS mode, frame
//! generation, frame rate, console, picture size), which it turns into the
//! layer's switches; the others are the switches themselves.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyNameTextW, MAPVK_VK_TO_VSC_EX, MapVirtualKeyW, VK_DOWN, VK_ESCAPE, VK_F1, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_TAB, VK_UP,
};
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId};

/// The left mouse button, as a key (`GetAsyncKeyState`).
const VK_LBUTTON: u16 = 0x01;

use super::ui::{Align, Canvas, Face, Overlay, Rgba, Style};
use super::{Host, HostList};

/// The menu's languages, in the order the setting cycles through.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Lang {
    Pt,
    En,
    Es,
}

/// A text in the three languages: Portuguese (Brazil), English, Spanish.
#[derive(Clone, Copy, Debug)]
pub(crate) struct L3(pub &'static str, pub &'static str, pub &'static str);

impl L3 {
    pub(crate) fn get(&self, lang: Lang) -> &'static str {
        match lang {
            Lang::Pt => self.0,
            Lang::En => self.1,
            Lang::Es => self.2,
        }
    }
}

/// The game's language setting (`SIXMOON_MENU_LANG`): the locale name the
/// layer tells the title is the console's, or empty for AUTO (Windows').
pub(crate) const LANG_VAR: &str = "SIXMOON_MENU_LANG";
/// This menu's own language (`SIXMOON_MENU_UI_LANG`): a locale name, or
/// empty for the game's.
pub(crate) const UI_LANG_VAR: &str = "SIXMOON_MENU_UI_LANG";

/// The locale the menu's language stands for, and the language a locale name
/// means ("pt-BR" and the like; anything else is English).
pub(crate) fn lang_of_locale(locale: &str) -> Lang {
    let l = locale.to_ascii_lowercase();
    if l.starts_with("pt") {
        Lang::Pt
    } else if l.starts_with("es") {
        Lang::Es
    } else {
        Lang::En
    }
}

/// Windows' display language of the user ("pt-BR"), for AUTO: the language
/// Windows itself shows in (not the region's formats, which may differ).
pub(crate) fn windows_locale() -> String {
    use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
    let mut name = [0u16; 85];
    // SAFETY: plain queries; room for LOCALE_NAME_MAX_LENGTH characters.
    let n = unsafe { LCIDToLocaleName(u32::from(GetUserDefaultUILanguage()), Some(&mut name), 0) };
    if n <= 1 {
        return "en-US".to_owned();
    }
    String::from_utf16_lossy(&name[..(n - 1) as usize])
}

/// The locale the layer runs with: the setting, or Windows' for AUTO.
pub(crate) fn locale() -> String {
    let set = get(LANG_VAR);
    if set.is_empty() { windows_locale() } else { set }
}

/// What the menu says, per language.
struct Texts {
    title: L3,
    tabs: [L3; 6],
    save_button: L3,
    help_click: L3,
    about_key: L3,
    about_bind: L3,
    about_head: L3,
    press_key: L3,
    key_changed: L3,
    more: L3,
    mouse_buttons: [L3; 5],
    help_pick: L3,
    help_change: L3,
    help_tab: L3,
    help_back: L3,
    live: L3,
    changed: L3,
    not_set: L3,
    /// What the DLSS settings show on a card that is not NVIDIA's.
    dlss_unavailable: L3,
    /// Said when one of them is changed there.
    dlss_nvidia_only: L3,
    actions: [L3; 8],
    about_actions: [L3; 8],
    /// Said after the first Enter on "close the game".
    confirm_quit: L3,
    confirm_import: L3,
    exported: L3,
    import_queued: L3,
    no_import: L3,
    save_failed: L3,
    rec_title: L3,
    rec_found: L3,
    rec_cpu: L3,
    rec_ram: L3,
    rec_gpu: L3,
    rec_will: L3,
    rec_low_ram: L3,
    rec_apply: L3,
    restart_ask: L3,
    preload_ask: L3,
    preload_again: L3,
    preload_title: L3,
    yes: L3,
    no: L3,
    confirm_preload: L3,
    saved_now: L3,
    saved_next: L3,
    saved_when_exe: L3,
    no_folder: L3,
    not_saved: L3,
    saved_start_yourself: L3,
    restart_failed: L3,
    reset_done: L3,
}

const T: Texts = Texts {
    title: L3("CONFIGURAÇÕES", "SETTINGS", "AJUSTES"),
    tabs: [
        L3("IMAGEM", "PICTURE", "IMAGEN"),
        L3("LUZ", "LIGHT", "LUZ"),
        L3("VELOCIDADE", "SPEED", "VELOCIDAD"),
        L3("CONTROLES", "CONTROLS", "CONTROLES"),
        L3("SISTEMA", "SYSTEM", "SISTEMA"),
        L3("AÇÕES", "ACTIONS", "ACCIONES"),
    ],
    save_button: L3("SALVAR", "SAVE", "GUARDAR"),
    help_click: L3("CLICAR", "CLICK", "CLIC"),
    about_key: L3("Fixo pela camada: para o jogo, o teclado e o mouse viram um controle de Xbox (o jogo só entende controle). As teclas não trocam de lugar aqui; as do próprio jogo são as de controle, nas opções dele.", "Set by the layer: to the game, the keyboard and the mouse are an Xbox pad (the game only knows pads). The keys cannot be moved here; the game's own are the pad's, in its options.", "Fijo por la capa: para el juego, el teclado y el ratón son un mando de Xbox (el juego solo entiende mandos). Las teclas no se cambian aquí; las del propio juego son las del mando, en sus opciones."),
    about_bind: L3("Enter ou clique para trocar: a próxima tecla (ou botão do mouse) que apertar vira este atalho. Esc cancela. Vale na hora e fica salvo.", "Enter or a click to change it: the next key (or mouse button) pressed becomes this binding. Esc cancels. Applies at once and is saved.", "Enter o clic para cambiarlo: la próxima tecla (o botón del ratón) que pulses será este atajo. Esc cancela. Vale al instante y queda guardado."),
    about_head: L3("Escolha uma linha para ver o que ela faz.", "Pick a line to see what it does.", "Elige una línea para ver qué hace."),
    press_key: L3("APERTE UMA TECLA...", "PRESS A KEY...", "PULSA UNA TECLA..."),
    key_changed: L3("Tecla trocada e salva", "Key changed and saved", "Tecla cambiada y guardada"),
    more: L3("MAIS", "MORE", "MÁS"),
    mouse_buttons: [L3("BOTÃO ESQ.", "LEFT BUTTON", "BOTÓN IZQ."), L3("BOTÃO DIR.", "RIGHT BUTTON", "BOTÓN DER."), L3("BOTÃO MEIO", "MIDDLE BUTTON", "BOTÓN CENTRAL"), L3("LATERAL 1", "SIDE 1", "LATERAL 1"), L3("LATERAL 2", "SIDE 2", "LATERAL 2")],
    help_pick: L3("ESCOLHER", "PICK", "ELEGIR"),
    help_change: L3("MUDAR", "CHANGE", "CAMBIAR"),
    help_tab: L3("ABA", "TAB", "PESTAÑA"),
    help_back: L3("VOLTAR", "BACK", "VOLVER"),
    live: L3("AO VIVO", "LIVE", "EN VIVO"),
    changed: L3("* = mudou: vale na próxima vez que o jogo abrir, salvo se AO VIVO", "* = changed: applies at the next start unless LIVE", "* = cambió: vale al próximo inicio, salvo si EN VIVO"),
    not_set: L3("não definido", "not set", "no definido"),
    dlss_unavailable: L3("Indisponível (só NVIDIA RTX)", "Unavailable (NVIDIA RTX only)", "No disponible (solo NVIDIA RTX)"),
    dlss_nvidia_only: L3("O DLSS só funciona em placas NVIDIA RTX. Nesta placa o jogo usa o upscaler dele (FidelityFX).", "DLSS only runs on NVIDIA RTX cards. On this card the game uses its own upscaler (FidelityFX).", "El DLSS solo funciona en tarjetas NVIDIA RTX. En esta tarjeta el juego usa su propio upscaler (FidelityFX)."),
    actions: [
        L3("SALVAR", "SAVE", "GUARDAR"),
        L3("PRÉ-TRADUZIR SHADERS (REINICIA O JOGO)", "PRELOAD SHADERS (RESTARTS THE GAME)", "PRETRADUCIR SHADERS (REINICIA EL JUEGO)"),
        L3("CONFIGURAÇÃO RECOMENDADA PARA ESTE PC", "RECOMMENDED SETTINGS FOR THIS PC", "AJUSTES RECOMENDADOS PARA ESTE PC"),
        L3("VOLTAR AOS PADRÕES", "RESET ALL TO PLAY DEFAULTS", "VOLVER A LOS VALORES PREDETERMINADOS"),
        L3("EXPORTAR SAVE", "EXPORT SAVE", "EXPORTAR PARTIDA"),
        L3("IMPORTAR SAVE (VALE NA PRÓXIMA VEZ)", "IMPORT SAVE (AT THE NEXT START)", "IMPORTAR PARTIDA (VALE LA PRÓXIMA VEZ)"),
        L3("FECHAR O JOGO", "QUIT THE GAME", "CERRAR EL JUEGO"),
        L3("FECHAR", "CLOSE", "CERRAR"),
    ],
    about_actions: [
        L3("Grava o que mudou. Se algo só valer depois de reiniciar, pergunta se reinicia agora.", "Saves what changed. If something applies only after a restart, asks whether to restart now.", "Guarda lo que cambió. Si algo solo vale tras reiniciar, pregunta si reinicia ahora."),
        L3("Traduz todos os shaders antes e depois abre o jogo de novo. Demora (até uns 20 minutos) e tira os engasgos da primeira vez. Uma versão nova pode pedir de novo.", "Makes every shader ahead, then starts the game again. Takes a while (up to about 20 minutes) and removes the first run's stutter. A new build may need it again.", "Traduce todos los shaders antes y luego abre el juego de nuevo. Tarda (hasta unos 20 minutos) y quita los tirones de la primera vez. Una versión nueva puede pedirlo otra vez."),
        L3("Lê o processador, a memória e a placa de vídeo e mostra a configuração de melhor desempenho para eles (console, DLSS, geração de quadros, memória).", "Reads the processor, the memory and the graphics card and shows the best-performing settings for them (console, DLSS, frame generation, memory).", "Lee el procesador, la memoria y la tarjeta gráfica y muestra los ajustes de mejor rendimiento para ellos (consola, DLSS, generación de cuadros, memoria)."),
        L3("Apaga o arquivo de configuração: os padrões do launcher na próxima vez.", "Removes the settings file: the launcher's defaults at the next start.", "Borra el archivo de ajustes: los valores del launcher la próxima vez."),
        L3("Copia o save do jogo para Documentos\\sixmoon saves (uma pasta com a data e a hora) e abre a pasta. Dá para guardar, mandar para outro PC ou importar depois.", "Copies the game's save to Documents\\sixmoon saves (a folder named with the date and time) and opens it. Keep it, take it to another PC or import it later.", "Copia la partida a Documentos\\sixmoon saves (una carpeta con la fecha y la hora) y la abre. Puedes guardarla, llevarla a otro PC o importarla después."),
        L3("Usa o save mais novo de Documentos\\sixmoon saves (uma exportação ou uma pasta com 'saves' dentro, posta lá). Ele entra na próxima vez que o jogo abrir, antes de carregar; o save de agora é guardado antes, numa pasta 'antes-de-importar'.", "Takes the newest save in Documents\\sixmoon saves (an export, or a folder with 'saves' in it put there). It goes in at the next start, before the game loads; the current save is kept first, in an 'antes-de-importar' folder.", "Usa la partida más nueva de Documentos\\sixmoon saves (una exportación o una carpeta con 'saves' dentro). Entra la próxima vez que se abra el juego, antes de cargar; la partida actual se guarda antes, en una carpeta 'antes-de-importar'."),
        L3("Salva o que mudou aqui no F1 e fecha o jogo, como o X da janela: o jogo é avisado antes de fechar. O progresso é o que o jogo já salvou sozinho.", "Saves what changed here in F1 and quits the game, as the window's close button does: the game is told before it closes. Your progress is what the game saved by itself.", "Guarda lo que cambió aquí en F1 y cierra el juego, como la X de la ventana: el juego recibe el aviso antes de cerrarse. El progreso es lo que el juego ya guardó solo."),
        L3("Fecha este menu. F1 ou Esc também fecham.", "Closes this menu. F1 or Esc close it too.", "Cierra este menú. F1 o Esc también lo cierran."),
    ],
    confirm_quit: L3("Enter de novo: salva e fecha o jogo", "Enter again: save and quit the game", "Enter de nuevo: guarda y cierra el juego"),
    confirm_import: L3("Clique ou Enter DE NOVO para confirmar: importar na próxima vez que o jogo abrir o save", "Click or Enter AGAIN to confirm: import at the next start the save", "Clic o Enter OTRA VEZ para confirmar: importar la próxima vez la partida"),
    exported: L3("Save exportado (a pasta abriu atrás do jogo: Alt+Tab):", "Save exported (the folder opened behind the game: Alt+Tab):", "Partida exportada (la carpeta se abrió detrás del juego: Alt+Tab):"),
    import_queued: L3("Pronto: o save entra quando o jogo abrir de novo (use FECHAR O JOGO e abra de novo)", "Done: the save goes in when the game starts again (use QUIT THE GAME and start it again)", "Listo: la partida entra cuando el juego se abra de nuevo (usa CERRAR EL JUEGO y ábrelo otra vez)"),
    no_import: L3("Nenhum save em Documentos\\sixmoon saves para importar", "No save in Documents\\sixmoon saves to import", "Ninguna partida en Documentos\\sixmoon saves para importar"),
    save_failed: L3("Não deu:", "Could not:", "No se pudo:"),
    rec_title: L3("CONFIGURAÇÃO RECOMENDADA", "RECOMMENDED SETTINGS", "AJUSTES RECOMENDADOS"),
    rec_found: L3("O QUE TEM NESTE PC", "WHAT THIS PC HAS", "LO QUE TIENE ESTE PC"),
    rec_cpu: L3("Processador", "Processor", "Procesador"),
    rec_ram: L3("Memória RAM", "RAM", "Memoria RAM"),
    rec_gpu: L3("Placa de vídeo", "Graphics card", "Tarjeta gráfica"),
    rec_will: L3("O QUE VAI FICAR (MELHOR DESEMPENHO)", "WHAT IT WILL BE (BEST PERFORMANCE)", "LO QUE QUEDARÁ (MEJOR RENDIMIENTO)"),
    rec_low_ram: L3("Atenção: com menos de 32 GB de RAM o jogo usa uns 16 GB só dele (já economizando) e o Windows vai usar o disco: espere engasgos. Deixe o arquivo de paginação do Windows automático, feche o resto e ligue o Resizable BAR na BIOS.", "Note: with less than 32 GB of RAM the game takes about 16 GB alone (already saving) and Windows will use the disk: expect stutter. Leave Windows' page file automatic, close everything else and turn Resizable BAR on in the BIOS.", "Atención: con menos de 32 GB de RAM el juego usa unos 16 GB solo (ya ahorrando) y Windows usará el disco: espera tirones. Deja el archivo de paginación de Windows automático, cierra lo demás y activa Resizable BAR en la BIOS."),
    rec_apply: L3("Aplicar e reiniciar o jogo agora?", "Apply and restart the game now?", "¿Aplicar y reiniciar el juego ahora?"),
    restart_ask: L3("Mudou algo que só vale quando o jogo abrir de novo. Reiniciar agora?", "Something changed that applies only at the next start. Restart now?", "Cambió algo que solo vale al próximo inicio. ¿Reiniciar ahora?"),
    preload_title: L3("PRÉ-TRADUZIR OS SHADERS?", "PRELOAD THE SHADERS?", "¿PRETRADUCIR LOS SHADERS?"),
    preload_ask: L3("Os shaders do jogo ainda não foram traduzidos antes com estas configurações. Vantagem: sem engasgos quando um efeito ou lugar aparece pela primeira vez. Demora uns 15 a 20 minutos: o jogo fecha, traduz tudo e abre de novo sozinho. Respondendo NÃO, não pergunta de novo (dá para fazer depois em F1, AÇÕES).", "The game's shaders were not translated ahead with these settings yet. Benefit: no stutter when an effect or place shows for the first time. Takes about 15 to 20 minutes: the game closes, translates everything and starts again by itself. Answering NO, it does not ask again (it can be done later in F1, ACTIONS).", "Los shaders del juego aún no se tradujeron antes con estos ajustes. Ventaja: sin tirones cuando un efecto o lugar aparece por primera vez. Tarda unos 15 a 20 minutos: el juego se cierra, traduce todo y se abre de nuevo solo. Respondiendo NO, no vuelve a preguntar (se puede hacer después en F1, ACCIONES)."),
    preload_again: L3("Desde a última pré-tradução o jogo mostrou muitas pipelines novas (ele mostra a maioria na primeira vez que carrega o mundo). Pré-traduzir de novo? Agora é bem mais rápido: os shaders já estão prontos, só as pipelines novas são montadas. Depois disso, quase nada engasga. Respondendo NÃO, não pergunta de novo até aparecerem muitas outras.", "Since the last preload the game showed many new pipelines (it shows most of them the first time it loads the world). Preload again? It is much quicker now: the shaders are ready, only the new pipelines are made. After that, hardly anything stutters. Answering NO, it does not ask again until many more show up.", "Desde la última pretraducción el juego mostró muchas pipelines nuevas (muestra la mayoría la primera vez que carga el mundo). ¿Pretraducir de nuevo? Ahora es mucho más rápido: los shaders ya están listos, solo se montan las pipelines nuevas. Después de eso, casi nada da tirones. Respondiendo NO, no vuelve a preguntar hasta que aparezcan muchas más."),
    yes: L3("SIM", "YES", "SÍ"),
    no: L3("NÃO", "NO", "NO"),
    confirm_preload: L3("Enter de novo: salva, fecha o jogo e pré-traduz", "Enter again: save, close the game and preload", "Enter de nuevo: guarda, cierra el juego y pretraduce"),
    saved_now: L3("Salvo. Já está valendo", "Saved. On now", "Guardado. Ya vale"),
    saved_next: L3("Salvo. Vale na próxima vez", "Saved. Applies at the next start", "Guardado. Vale la próxima vez"),
    saved_when_exe: L3("Salvo. Vale quando o sixmoon.exe abrir o jogo", "Saved. Applies when sixmoon.exe starts the game", "Guardado. Vale cuando sixmoon.exe abra el juego"),
    no_folder: L3("Sem pasta para o arquivo de configuração", "No folder for the settings file", "Sin carpeta para el archivo de ajustes"),
    not_saved: L3("Não deu para gravar o arquivo de configuração", "Could not save the settings file", "No se pudo guardar el archivo de ajustes"),
    saved_start_yourself: L3("Salvo. Abra o launcher de novo você mesmo", "Saved. Start the launcher again yourself", "Guardado. Abre el launcher de nuevo tú mismo"),
    restart_failed: L3("Salvo, mas o reinício falhou", "Saved, but the restart failed", "Guardado, pero el reinicio falló"),
    reset_done: L3("Padrões restaurados. Valem na próxima vez", "Reset. Play defaults at the next start", "Valores restaurados. Valen la próxima vez"),
};

/// The tabs, in order; the last one holds the actions.
const TABS: usize = 6;
const CONTROLS_TAB: usize = 3;
const ACTIONS_TAB: usize = 5;
/// The action that preloads shaders.
const PRELOAD: usize = 1;
/// The actions that copy the save out and back in.
const EXPORT: usize = 4;
const IMPORT: usize = 5;
/// The action that quits the game.
const QUIT: usize = 6;
/// The setting that turns MFG Unlocker on.
const MFG: &str = "SIXMOON_MFG_UNLOCKER";
/// The last line of the box: where this build comes from.
const REPO: &str = "sixmoon · srmoon · base: foxhound · GPL-3.0";

/// A setting: the variable, its tab, its name, the values it takes (`""`: not
/// set, the build's own default), whether a change applies at once, and what
/// is said of it while it is picked.
struct Item {
    var: &'static str,
    tab: usize,
    label: L3,
    values: &'static [(&'static str, L3)],
    live: bool,
    about: L3,
}

const ON: L3 = L3("Ligado", "On", "Activado");
const OFF: L3 = L3("Desligado", "Off", "Desactivado");
const ON_UNSET: &[(&str, L3)] = &[("1", ON), ("", OFF)];
const UNSET_ON: &[(&str, L3)] = &[("", OFF), ("1", ON)];
const STAGES: &[(&str, L3)] = &[("2", L3("2 (tudo)", "2 (all)", "2 (todo)")), ("1", L3("1", "1", "1")), ("0", OFF)];
const fn same(s: &'static str) -> L3 {
    L3(s, s, s)
}

/// The first value of each is what the launcher starts with.
#[rustfmt::skip]
const ITEMS: &[Item] = &[
    // ---- Imagem ----
    Item { var: "SIXMOON_MENU_DLSS", tab: 0, label: L3("DLSS", "DLSS", "DLSS"), values: &[("quality", L3("Qualidade", "Quality", "Calidad")), ("balanced", L3("Equilibrado", "Balanced", "Equilibrado")), ("performance", L3("Desempenho", "Performance", "Rendimiento")), ("ultraperformance", L3("Ultra desempenho", "Ultra performance", "Ultra rendimiento")), ("dlaa", L3("DLAA (nativo)", "DLAA (native)", "DLAA (nativo)")), ("off", OFF)], live: false,
        about: L3("O upscaler da NVIDIA (só placas RTX) no lugar do do jogo. Qualidade = melhor imagem; Desempenho = mais fps; Ultra desempenho = o mais leve, para placa fraca (imagem mais mole; use com o modelo L); DLAA = sem upscale, mais pesado; Desligado = o upscaler do próprio jogo.", "NVIDIA's upscaler (RTX cards only) in place of the game's. Quality = best picture; Performance = more fps; Ultra performance = the lightest, for a weak card (softer picture; use it with model L); DLAA = no upscale, heavier; Off = the game's own upscaler.", "El upscaler de NVIDIA en lugar del del juego. Calidad = mejor imagen; Rendimiento = más fps; DLAA = sin upscale, más pesado; Desactivado = el del propio juego.") },
    Item { var: "SIXMOON_MENU_FRAMEGEN", tab: 0, label: L3("Geração de quadros", "Frame generation", "Generación de cuadros"), values: &[("0", OFF), ("2", same("2x")), ("3", same("3x")), ("4", same("4x")), ("5", same("5x")), ("6", L3("6x (máximo)", "6x (most)", "6x (máximo)")), ("7", L3("Dinâmico (RTX 50)", "Dynamic (RTX 50)", "Dinámico (RTX 50)"))], live: false,
        about: L3("Quadros que a placa gera entre os renderizados: 2x mostra o dobro, 4x o quádruplo. Mais de 2x só em RTX 50. Dinâmico: a placa escolhe sozinha quantos gerar para chegar na taxa do monitor (só RTX 50; nas outras fica 2x). Aumenta a fluidez, não a resposta dos controles.", "Frames the card makes between the rendered ones: 2x shows twice as many, 4x four times. More than 2x needs an RTX 50. Dynamic: the card picks how many to make to reach the display's refresh rate (RTX 50 only; 2x on others). Smoother, not more responsive.", "Cuadros que la tarjeta genera entre los renderizados: 2x muestra el doble, 4x el cuádruple. Más de 2x solo en RTX 50. Dinámico: la tarjeta elige cuántos generar para llegar a la tasa del monitor (solo RTX 50; en las demás queda 2x). Más fluidez, no más respuesta.") },
    Item { var: "SIXMOON_MENU_FG_TYPE", tab: 0, label: L3("Tipo de geração", "Frame gen type", "Tipo de generación"), values: &[("auto", same("Auto")), ("dlss", same("DLSS")), ("fsr", L3("FSR 3 (placas antigas)", "FSR 3 (older cards)", "FSR 3 (tarjetas antiguas)"))], live: false,
        about: L3("Auto: DLSS onde a placa tem (RTX 40 e 50), senão FSR 3. FSR 3: o da AMD, só 2x, precisa dos arquivos da AMD.", "Auto: DLSS where the card has it (RTX 40 and 50), else FSR 3. FSR 3: AMD's, 2x at most, needs AMD's files.", "Auto: DLSS donde la tarjeta lo tiene (RTX 40 y 50), si no FSR 3. FSR 3: el de AMD, solo 2x, necesita los archivos de AMD.") },
    Item { var: MFG, tab: 0, label: L3("MFG Unlocker (RTX 20/30)", "MFG Unlocker (RTX 20/30)", "MFG Unlocker (RTX 20/30)"), values: UNSET_ON, live: false,
        about: L3("Um mod de terceiros: geração de quadros DLSS em RTX 20 e 30. Ligado: baixa do GitHub dele na próxima vez e roda. A NVIDIA não dá suporte; se o jogo falhar, desligue.", "A mod, not ours: DLSS frame generation on RTX 20 and 30 cards. On: downloaded from its GitHub at the next start, then run. NVIDIA does not support it; if the game fails, turn it off.", "Un mod de terceros: generación de cuadros DLSS en RTX 20 y 30. Activado: se descarga de su GitHub la próxima vez y se ejecuta. NVIDIA no lo soporta; si el juego falla, desactívalo.") },
    Item { var: "SIXMOON_MENU_FPS", tab: 0, label: L3("Limite de fps", "Frame rate cap", "Límite de fps"), values: &[("1000", L3("Sem limite", "None", "Sin límite")), ("120", same("120")), ("60", same("60")), ("30", L3("30 (do jogo)", "30 (the game's)", "30 (del juego)"))], live: false,
        about: L3("Trava dos quadros renderizados por segundo. 30 é o ritmo original do jogo no Xbox.", "A cap on the frames rendered a second. 30 is the game's own pace on the Xbox.", "Tope de cuadros renderizados por segundo. 30 es el ritmo original del juego en Xbox.") },
    Item { var: "SIXMOON_MENU_CONSOLE", tab: 0, label: L3("Console", "Console", "Consola"), values: &[("series-x", same("Series X")), ("series-s", L3("Series S (mais rápido)", "Series S (faster)", "Series S (más rápido)"))], live: false,
        about: L3("O perfil de Xbox que o jogo vê. Series X: 1440p, tudo ligado. Series S: 720p interno, mais leve e mais borrado.", "The Xbox profile the game sees. Series X: 1440p, everything on. Series S: 720p inside, lighter and softer.", "El perfil de Xbox que ve el juego. Series X: 1440p, todo activado. Series S: 720p interno, más ligero y borroso.") },
    Item { var: "SIXMOON_MENU_RES", tab: 0, label: L3("Imagem no Series X", "Series X picture", "Imagen en Series X"), values: &[("1440", same("2560x1440")), ("1080to1440", L3("1080p para 1440p", "1080p to 1440p", "1080p a 1440p")), ("4k", same("3840x2160"))], live: false,
        about: L3("Tamanho da imagem. 1080p para 1440p: renderiza em 1080p e o jogo amplia. 3840x2160: a saída 4K original, pesada. Com DLSS ligado, quem decide o tamanho da cena é o modo do DLSS (Desempenho e Ultra desempenho deixam mais leve).", "The picture's size. 1080p to 1440p: rendered at 1080p and upscaled by the game. 3840x2160: the stock 4K output, heavy. With DLSS on, the DLSS mode sets the scene's size (Performance and Ultra performance are lighter).", "Tamaño de la imagen. 1080p a 1440p: se renderiza en 1080p y el juego amplía. 3840x2160: la salida 4K original, pesada. Con DLSS activado, el modo de DLSS decide el tamaño de la escena (Rendimiento y Ultra rendimiento son más ligeros).") },
    Item { var: "SIXMOON_DLSS_PRESET", tab: 0, label: L3("Modelo do DLSS", "DLSS model", "Modelo del DLSS"), values: &[("", L3("Padrão", "Default", "Predeterminado")), ("k", same("K")), ("j", same("J")), ("m", same("M")), ("l", same("L"))], live: false,
        about: L3("O 'cérebro' que o DLSS usa para montar a imagem. Padrão: a NVIDIA escolhe. K: equilibrado, bom em qualquer RTX. M: mais nítido, feito para o DLSS em Desempenho, melhor em RTX 40 e 50. L: o mais forte, feito para o Ultra desempenho, melhor em RTX 50 (pesa um pouco mais). J: parecido com o K, mais macio. Imagem estranha? Volte ao Padrão.", "The 'brain' DLSS builds the picture with. Default: NVIDIA picks. K: balanced, fine on any RTX. M: sharper, made for DLSS on Performance, best on RTX 40 and 50. L: the strongest, made for Ultra performance, best on RTX 50 (a little heavier). J: like K, softer. Odd picture? Go back to Default.", "El 'cerebro' que usa el DLSS para armar la imagen. Predeterminado: NVIDIA elige. K: equilibrado, bueno en cualquier RTX. M: más nítido, hecho para el DLSS en Rendimiento, mejor en RTX 40 y 50. L: el más fuerte, hecho para Ultra rendimiento, mejor en RTX 50 (pesa un poco más). J: parecido al K, más suave. ¿Imagen rara? Vuelve al Predeterminado.") },
    // ---- Luz ----
    Item { var: "SIXMOON_AMBIENT", tab: 1, label: L3("Luz indireta estimada", "Light estimate", "Luz indirecta estimada"), values: &[("0.8", same("0.8")), ("1", same("1")), ("0.5", same("0.5")), ("", OFF)], live: false,
        about: L3("O jogo calcula a luz indireta por ray tracing, que aqui não roda. Isto estima essa luz: maior = ambientes mais claros; desligado = sombras pretas.", "The game traces rays for its indirect light, which does not run here. This estimates that light: higher = brighter rooms; off = black shadows.", "El juego calcula la luz indirecta por ray tracing, que aquí no funciona. Esto la estima: más alto = ambientes más claros; desactivado = sombras negras.") },
    Item { var: "SIXMOON_AMBIENT_SPECULAR", tab: 1, label: L3("Reflexos estimados", "Reflection estimate", "Reflejos estimados"), values: ON_UNSET, live: false,
        about: L3("Estimativa dos reflexos no lugar dos do ray tracing.", "An estimate of the reflections in place of the ray-traced ones.", "Estimación de los reflejos en lugar de los del ray tracing.") },
    Item { var: "SIXMOON_AMBIENT_AIR", tab: 1, label: L3("Limite da neblina", "Fog cap", "Límite de la niebla"), values: &[("1.5", same("1.5")), ("1", same("1")), ("2", same("2")), ("", L3("Nenhum", "None", "Ninguno"))], live: false,
        about: L3("Sem ray tracing a neblina dos ambientes fica clara demais. Isto limita quanto o ar espalha de luz.", "Without ray tracing the air of a room is lit too much. This bounds what the air scatters.", "Sin ray tracing la niebla de los ambientes queda demasiado clara. Esto limita cuánta luz dispersa el aire.") },
    Item { var: "SIXMOON_BVH_BUILDER", tab: 1, label: L3("Ray tracing (lento, bugado)", "Ray tracing (slow, broken)", "Ray tracing (lento, roto)"), values: UNSET_ON, live: false,
        about: L3("O ray tracing do próprio jogo. Hoje: muito lento e com a imagem quebrada. Deixe desligado.", "The game's own ray tracing. Today: very slow, with a broken picture. Leave it off.", "El ray tracing del propio juego. Hoy: muy lento y con la imagen rota. Déjalo desactivado.") },
    Item { var: "SIXMOON_WATER_LIGHT", tab: 1, label: L3("Luz da água", "Water light", "Luz del agua"), values: &[("", ON), ("0", OFF)], live: false,
        about: L3("Dois programas de luz da água. Desligado: água mais escura e azul, sem blocos pretos, e uns 15 ms a menos na placa.", "Two of the game's water light programs. Off: darker, bluer water without black blocks, and about 15 ms less on the card.", "Dos programas de luz del agua. Desactivado: agua más oscura y azul, sin bloques negros, y unos 15 ms menos en la tarjeta.") },
    Item { var: "SIXMOON_LEAVE_OUT", tab: 1, label: L3("Calor e decal defrag", "Heat haze and decal defrag", "Calor y decal defrag"), values: &[("02384a60fda6f2d0,731a39171b568298", L3("Deixados de fora", "Left out", "Omitidos")), ("", L3("Rodam (lento, borra)", "Run (slower, smears)", "Se ejecutan (lento, borra)"))], live: false,
        about: L3("Dois passos que borram blocos da imagem, também na água. Deixados de fora = imagem limpa e mais fps.", "Two passes that smear blocks of the picture, on water too. Left out = a clean picture and more fps.", "Dos pasos que emborronan bloques de la imagen, también en el agua. Omitidos = imagen limpia y más fps.") },
    Item { var: "SIXMOON_EARLY_DEPTH", tab: 1, label: L3("Teste de profundidade cedo", "Early depth test", "Test de profundidad temprano"), values: ON_UNSET, live: false,
        about: L3("Os pixel shaders testam a profundidade antes, como no console. Ligado = mais fps; só desligue para testar.", "Pixel programs keep the console's early depth test. On = more fps; turn it off only to test.", "Los pixel shaders prueban la profundidad antes, como en la consola. Activado = más fps; desactívalo solo para probar.") },
    // ---- Velocidade ----
    Item { var: "SIXMOON_LEAN", tab: 2, label: L3("Economizar memória", "Save memory", "Ahorrar memoria"), values: &[("", OFF), ("1", ON)], live: false,
        about: L3("Menos cópias da memória do jogo, sobras liberadas e as cópias que sobram na memória da placa de vídeo no lugar da RAM (precisa do Resizable BAR ligado; sem ele ficam na RAM). Medido: de 21 para 16 a 17 GB de RAM, com os mesmos fps.", "Fewer host copies of the game's memory, spares freed, and the copies left in the graphics card's memory instead of RAM (needs Resizable BAR on; without it they stay in RAM). Measured: 21 down to 16-17 GB of RAM, at the same fps.", "Menos copias de la memoria del juego, sobras liberadas y las copias que quedan en la memoria de la tarjeta en lugar de la RAM (necesita Resizable BAR activado; sin él quedan en la RAM). Medido: de 21 a 16-17 GB de RAM, con los mismos fps.") },
    Item { var: "SIXMOON_WC_NO_BACK", tab: 2, label: L3("Pular cópias grandes", "Skip big copy-backs", "Saltar copias grandes"), values: ON_UNSET, live: false,
        about: L3("Não copia de volta o que os shaders escrevem em buffers grandes. Ligado = mais fps.", "Shader writes into big write-combined copies are not copied back. On = more fps.", "No copia de vuelta lo que los shaders escriben en búferes grandes. Activado = más fps.") },
    Item { var: "SIXMOON_SOFT_VIEWS", tab: 2, label: L3("Views leves (sem travar)", "Soft views (no cut freezes)", "Vistas ligeras (sin congelar)"), values: &[("copies", ON), ("", OFF)], live: false,
        about: L3("Evita as travadas nos cortes de cena.", "No freezes at scene cuts.", "Evita las congeladas en los cortes de escena.") },
    Item { var: "SIXMOON_TEXTURE_NO_WAIT", tab: 2, label: L3("Texturas sem espera", "Texture no wait", "Texturas sin espera"), values: ON_UNSET, live: false,
        about: L3("Não espera a textura subir: ela pode aparecer um quadro depois. Ligado = mais fps.", "Does not wait for a texture's upload: it may show a frame later. On = more fps.", "No espera a que la textura suba: puede aparecer un cuadro después. Activado = más fps.") },
    Item { var: "SIXMOON_RELAY", tab: 2, label: L3("Relay (velocidade)", "Relay (speed)", "Relay (velocidad)"), values: STAGES, live: false,
        about: L3("Envios à placa vão na frente e pousam numa thread própria. 2 = tudo; 0 = o jeito antigo, lento.", "Submissions go ahead and land on a thread of their own. 2 = all; 0 = the old, slow way.", "Los envíos a la tarjeta van por delante y aterrizan en un hilo propio. 2 = todo; 0 = el modo antiguo, lento.") },
    Item { var: "SIXMOON_CARD_STEPS", tab: 2, label: L3("Passos na placa", "Card steps", "Pasos en la tarjeta"), values: STAGES, live: false,
        about: L3("Cópias que precisam do que a placa escreveu são feitas na própria placa em vez de esperar. 2 = tudo.", "Copies that need what the card wrote are done on the card instead of waiting. 2 = all.", "Las copias que necesitan lo que escribió la tarjeta se hacen en la tarjeta en vez de esperar. 2 = todo.") },
    Item { var: "SIXMOON_INDIRECT_BATCH", tab: 2, label: L3("Lote de desenhos indiretos", "Indirect batch", "Lote de dibujos indirectos"), values: STAGES, live: false,
        about: L3("Agrupa os desenhos indiretos. 2 = tudo.", "Batches the indirect draws. 2 = all.", "Agrupa los dibujos indirectos. 2 = todo.") },
    Item { var: "SIXMOON_CARD_BUFFERS_MIN_KB", tab: 2, label: L3("Comparar na placa de (KB)", "Card compares from (KB)", "Comparar en la tarjeta desde (KB)"), values: &[("64", same("64")), ("1024", same("1024"))], live: false,
        about: L3("Buffers deste tamanho para cima ficam na memória da placa. 64 = mais buffers lá, menos CPU.", "Buffers of this size and up live in the card's memory. 64 = more of them there, less CPU.", "Los búferes de este tamaño en adelante viven en la memoria de la tarjeta. 64 = más allí, menos CPU.") },
    Item { var: "SIXMOON_PORT_CONSTANTS", tab: 2, label: L3("Constantes no lugar", "Constants heap in place", "Constantes en el sitio"), values: UNSET_ON, live: false,
        about: L3("Lê o heap de constantes do jogo no lugar: menos CPU, mas em placas de 12 GB a placa espera (mais lento no total).", "The game's constants heap read in place: less CPU, but on a 12 GB card the GPU then waits (slower overall).", "Lee el heap de constantes del juego en el sitio: menos CPU, pero en tarjetas de 12 GB la tarjeta espera (más lento en total).") },
    // ---- Sistema ----
    Item { var: LANG_VAR, tab: 4, label: L3("Idioma do jogo", "Game language", "Idioma del juego"), values: &[("", L3("Auto (o do Windows)", "Auto (Windows')", "Auto (el de Windows)")), ("pt-BR", same("Português (Brasil)")), ("en-US", same("English")), ("es-ES", same("Español (España)")), ("es-MX", same("Español (México)")), ("fr-FR", same("Français")), ("de-DE", same("Deutsch")), ("it-IT", same("Italiano")), ("pl-PL", same("Polski")), ("ru-RU", same("Русский")), ("ja-JP", same("日本語")), ("ko-KR", same("한국어")), ("zh-Hans", same("中文 (简体)")), ("zh-Hant", same("中文 (繁體)"))], live: false,
        about: L3("O idioma que a camada informa ao jogo como idioma do console (os 13 que o jogo aceita). Vale quando o jogo abrir de novo.", "The language the layer tells the game is the console's (the 13 the game accepts). Applies at the next start.", "El idioma que la capa informa al juego como idioma de la consola (los 13 que acepta el juego). Vale al próximo inicio.") },
    Item { var: UI_LANG_VAR, tab: 4, label: L3("Idioma deste menu", "This menu's language", "Idioma de este menú"), values: &[("", L3("Igual ao do jogo", "Same as the game's", "Igual que el juego")), ("pt-BR", same("Português")), ("en-US", same("English")), ("es-ES", same("Español"))], live: true,
        about: L3("O idioma deste menu (F1), ao vivo.", "This menu's (F1) language, at once.", "El idioma de este menú (F1), al instante.") },
    Item { var: "SIXMOON_FPS_LINE", tab: 4, label: L3("FPS no canto da tela", "FPS at the top", "FPS en la esquina"), values: &[("0", OFF), ("1", ON)], live: true,
        about: L3("A linha FPS no canto superior esquerdo. Ao vivo: muda na hora.", "The FPS line in the top left corner. Live: changes at once.", "La línea FPS en la esquina superior izquierda. En vivo: cambia al instante.") },
    Item { var: "SIXMOON_NOTICE", tab: 4, label: L3("Aviso no início", "Start notice", "Aviso al inicio"), values: &[("", ON), ("0", OFF)], live: false,
        about: L3("O texto sobre a placa e a geração de quadros nos primeiros 30 segundos.", "The text about the card and frame generation in the first 30 seconds.", "El texto sobre la tarjeta y la generación de cuadros en los primeros 30 segundos.") },
    Item { var: "SIXMOON_PANEL", tab: 4, label: L3("Painel de números (F3)", "Stats panel (F3)", "Panel de números (F3)"), values: &[("0", OFF), ("1", ON)], live: true,
        about: L3("Números da camada (fps, cópias, memória) no canto da tela. F3 também liga e desliga. Custa um pouco de fps.", "The layer's numbers (fps, copies, memory) in the corner. F3 shows and hides it too. Costs a little fps.", "Números de la capa (fps, copias, memoria) en la esquina. F3 también lo muestra y oculta. Cuesta un poco de fps.") },
    Item { var: "SIXMOON_FULLSCREEN", tab: 4, label: L3("Tela cheia (sem borda)", "Fullscreen (no border)", "Pantalla completa (sin borde)"), values: UNSET_ON, live: false,
        about: L3("Janela sem borda do tamanho do monitor.", "A borderless window the size of the monitor.", "Ventana sin borde del tamaño del monitor.") },
    Item { var: "SIXMOON_MOUSE_LOOK", tab: CONTROLS_TAB, label: L3("Mouse na câmera", "Mouse look", "Ratón en la cámara"), values: &[("", OFF), ("1", L3("Normal", "Normal", "Normal")), ("0.5", L3("Lento", "Slow", "Lento")), ("2", L3("Rápido", "Fast", "Rápido"))], live: false,
        about: L3("O mouse gira a câmera como o stick direito; botão esquerdo atira (RT) e o direito mira (LT). O mouse fica preso e escondido na janela; uma setinha aparece enquanto o mouse for o último usado. Vale quando o jogo abrir de novo.", "The mouse turns the camera as the right stick; the left button fires (RT), the right one aims (LT). The mouse stays hidden inside the window; a pointer shows while the mouse was used last. Applies at the next start.", "El ratón gira la cámara como el stick derecho; el botón izquierdo dispara (RT) y el derecho apunta (LT). El ratón queda oculto dentro de la ventana; se dibuja un puntero mientras el ratón sea el último usado. Vale al próximo inicio.") },
    Item { var: "SIXMOON_MOUSE_CAPTURE", tab: CONTROLS_TAB, label: L3("Prender o mouse", "Mouse capture", "Capturar el ratón"), values: UNSET_ON, live: false,
        about: L3("O mouse fica preso e escondido na janela do jogo (Mouse na câmera já faz isso).", "The mouse stays hidden inside the game's window (mouse look does this by itself).", "El ratón queda oculto dentro de la ventana del juego (el ratón en la cámara ya lo hace).") },
    Item { var: "SIXMOON_IME_ENGLISH", tab: 4, label: L3("Teclado em inglês", "English keyboard", "Teclado en inglés"), values: UNSET_ON, live: false,
        about: L3("Força o layout de teclado em inglês dentro do jogo.", "Forces the English keyboard layout inside the game.", "Fuerza la disposición de teclado en inglés dentro del juego.") },
];

/// What the PC has, for the recommended settings.
#[derive(Clone, Debug, Default)]
struct Pc {
    cpu: String,
    threads: usize,
    ram_mb: u64,
    gpu: String,
    vram_mb: u64,
}

impl Pc {
    fn read() -> Pc {
        let (gpu, vram) = sixmoon_shader::emit::host::hardware_adapter().map(|(_, name, vram)| (name, vram)).unwrap_or_default();
        Pc {
            cpu: cpu_name().unwrap_or_default(),
            threads: std::thread::available_parallelism().map_or(0, |n| n.get()),
            ram_mb: crate::residency::total_ram().unwrap_or(0) >> 20,
            gpu: gpu.trim().to_owned(),
            vram_mb: vram >> 20,
        }
    }
}

/// The processor's name, as Windows keeps it.
fn cpu_name() -> Option<String> {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, value) = (wide("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"), wide("ProcessorNameString"));
    let mut buffer = [0u16; 128];
    let mut bytes = (buffer.len() * 2) as u32;
    // SAFETY: room for `bytes` bytes.
    let error = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buffer.as_mut_ptr().cast(), &mut bytes)
    };
    if error != 0 {
        return None;
    }
    let n = (bytes as usize / 2).saturating_sub(1).min(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..n]).trim().to_owned())
}

/// The model number of an RTX card's name (5090, 4070, ...).
fn rtx_model(gpu: &str) -> Option<u32> {
    let upper = gpu.to_ascii_uppercase();
    let at = upper.find("RTX")?;
    let digits: String = upper[at + 3..].trim_start().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok().filter(|m: &u32| (2000..10000).contains(m))
}

/// The settings that play best on `pc`: the variable and its value, in the
/// menu's order. The layer's time is the CPU's (the card idles), so the
/// picture's settings follow the card's memory and class, and memory comes
/// first: with less RAM the lean copies and the smaller console.
fn recommend(pc: &Pc) -> Vec<(&'static str, &'static str)> {
    let model = rtx_model(&pc.gpu);
    let class = model.map_or(0, |m| m % 100);
    let series = model.map_or(0, |m| m / 100);
    // Series X (the full textures) from 32 GB of RAM and a 12 GB card on: with "save memory",
    // which these PCs get below 48 GB, it takes 16-17 GB of RAM. Windows shows a 32 GB PC as a
    // little under 32 GB, and a 12 GB card as a little under 12 GB. Series S below that: its
    // textures are smaller (a player with 32 GB and an RTX 4070 Ti found them worse).
    let big = pc.vram_mb >= 11 * 1024 && pc.ram_mb >= 28 * 1024;
    let dlss = match (model, class) {
        (None, _) => "off",
        (Some(_), c) if c >= 80 && pc.vram_mb >= 14 * 1024 => "quality",
        (Some(_), c) if c >= 70 => "balanced",
        _ => "performance",
    };
    let framegen = match series {
        50 => "4",
        40 => "2",
        _ => "0",
    };
    vec![
        ("SIXMOON_MENU_CONSOLE", if big { "series-x" } else { "series-s" }),
        ("SIXMOON_MENU_RES", "1440"),
        ("SIXMOON_MENU_DLSS", dlss),
        ("SIXMOON_MENU_FRAMEGEN", framegen),
        ("SIXMOON_MENU_FG_TYPE", "auto"),
        ("SIXMOON_MFG_UNLOCKER", ""),
        // 60 rendered at most: the game renders 25 to 33 in its world, so this only stops the
        // title screen and menus running at hundreds a second for nothing.
        ("SIXMOON_MENU_FPS", "60"),
        ("SIXMOON_LEAN", if pc.ram_mb < 48 * 1024 { "1" } else { "" }),
        ("SIXMOON_MOUSE_LOOK", "1"),
        ("SIXMOON_FULLSCREEN", "1"),
    ]
}

/// The size of the file of the pipelines the title has created
/// (`known-pipelines.bin` in the pipeline library's folder): 0 if none.
fn known_pipelines_bytes() -> u64 {
    crate::pipeline::library_folder()
        .and_then(|d| std::fs::metadata(d.join("known-pipelines.bin")).ok())
        .map_or(0, |m| m.len())
}

/// The file that says the recommended settings were offered on this PC.
fn recommended_mark() -> Option<std::path::PathBuf> {
    let home = match std::env::var_os("SIXMOON_HOME") {
        Some(home) => std::path::PathBuf::from(home),
        None => std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("sixmoon"),
    };
    Some(home.join("recommended"))
}

/// The language the menu shows in now: its own setting, else the game's.
fn lang() -> Lang {
    let own = get(UI_LANG_VAR);
    lang_of_locale(&if own.trim().is_empty() { locale() } else { own })
}

fn get(var: &str) -> String {
    std::env::var(var).unwrap_or_default()
}

/// Where the menu saves: the file `SIXMOON_MENU_FILE` names (`sixmoon play` sets it); else,
/// however the game was started (a script, another launcher), the one `sixmoon play` reads at
/// every start, `sixmoon-settings.txt` in `SIXMOON_HOME` or `%LOCALAPPDATA%\sixmoon`.
fn settings_file() -> Option<std::path::PathBuf> {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
    set("SIXMOON_MENU_FILE")
        .or_else(|| set("SIXMOON_HOME").map(|home| home.join("sixmoon-settings.txt")))
        .or_else(|| set("LOCALAPPDATA").map(|base| base.join("sixmoon").join("sixmoon-settings.txt")))
}

pub(crate) fn warmup_seconds() -> Option<u64> {
    get("SIXMOON_WARMUP_RESTART").parse().ok().filter(|s| *s > 0)
}

/// How long the start's notice shows.
const NOTICE_FOR: Duration = Duration::from_secs(20);

/// The start's notice ([`Menu::draw`]): the card and what it does for frame
/// generation (`crate::streamline::notice`, in the menu's language), and, on
/// the warm-up start, that the game restarts by itself. `SIXMOON_NOTICE=0`:
/// none.
fn start_notice() -> Vec<String> {
    if get("SIXMOON_NOTICE") == "0" {
        return Vec::new();
    }
    let lang = lang();
    let mut lines = Vec::new();
    if let Some(seconds) = warmup_seconds() {
        lines.push(L3(
            "Primeira vez desta versão: {s} segundos depois de entrar no jogo, ele reinicia sozinho uma vez (um aquecimento que tira os engasgos).",
            "First start of this version: {s} seconds after you get into the game, it restarts by itself once (a warm-up that removes the stutter).",
            "Primera vez de esta versión: {s} segundos después de entrar al juego, se reinicia solo una vez (un calentamiento que quita los tirones).",
        ).get(lang).replace("{s}", &seconds.to_string()));
    }
    if !nvidia_card() {
        lines.push(T.dlss_nvidia_only.get(lang).to_owned());
    }
    let rtx50 = crate::streamline::adapter_name().is_some_and(|n| n.to_ascii_uppercase().contains("RTX 50"));
    for line in crate::streamline::notice() {
        if rtx50 && line == "MORE THAN 2X NEEDS AN RTX 50 CARD" {
            continue;
        }
        lines.push(notice_line(&line, lang));
    }
    lines
}

/// One of `crate::streamline::notice`'s lines in the menu's language.
fn notice_line(line: &str, lang: Lang) -> String {
    if let Some(name) = line.strip_prefix("GPU: ") {
        // (The card's own name as Windows writes it, not the dots' capitals.)
        let name = crate::streamline::adapter_name().map_or_else(|| name.to_owned(), |n| n.trim().to_owned());
        return format!("{}: {name}", L3("Placa de vídeo", "Graphics card", "Tarjeta gráfica").get(lang));
    }
    const LINES: &[(&str, L3)] = &[
        ("FRAME GEN: DLSS, SUPPORTED HERE (F1 MENU: 2X-6X)", L3("Geração de quadros: DLSS, funciona nesta placa (F1, IMAGEM: 2x a 6x)", "Frame generation: DLSS, supported here (F1, PICTURE: 2x to 6x)", "Generación de cuadros: DLSS, funciona en esta tarjeta (F1, IMAGEN: 2x a 6x)")),
        ("MORE THAN 2X NEEDS AN RTX 50 CARD", L3("Mais de 2x precisa de uma RTX 50", "More than 2x needs an RTX 50", "Más de 2x necesita una RTX 50")),
        ("DLSS FRAME GEN: NVIDIA DLSS FILES NOT FOUND", L3("Geração de quadros DLSS: os arquivos da NVIDIA não foram encontrados", "DLSS frame generation: NVIDIA's files were not found", "Generación de cuadros DLSS: no se encontraron los archivos de NVIDIA")),
        ("DLSS FRAME GEN: NOT ON THIS CARD (RTX 40 AND UP)", L3("Geração de quadros DLSS: não funciona nesta placa (precisa de RTX 40 ou mais nova)", "DLSS frame generation: not on this card (RTX 40 and newer)", "Generación de cuadros DLSS: no funciona en esta tarjeta (RTX 40 o más nueva)")),
        ("FRAME GEN: DLSS, UNLOCKED BY A MOD (F1 MENU: 2X-6X)", L3("Geração de quadros: DLSS, liberada por um mod (F1: 2x a 6x)", "Frame generation: DLSS, unlocked by a mod (F1: 2x to 6x)", "Generación de cuadros: DLSS, desbloqueada por un mod (F1: 2x a 6x)")),
        ("NVIDIA DOES NOT SUPPORT IT: IF IT FAILS, REMOVE IT", L3("A NVIDIA não dá suporte a isso: se falhar, desligue", "NVIDIA does not support it: if it fails, turn it off", "NVIDIA no lo soporta: si falla, desactívalo")),
        ("USING AMD FSR 3 FRAME GEN INSTEAD: 2X AT MOST", L3("Usando a geração de quadros FSR 3 da AMD: até 2x", "Using AMD FSR 3 frame generation instead: 2x at most", "Usando la generación de cuadros FSR 3 de AMD: hasta 2x")),
        ("FRAME GEN: AMD FSR 3 (CHOSEN IN F1), 2X AT MOST", L3("Geração de quadros: FSR 3 da AMD (escolhida no F1), até 2x", "Frame generation: AMD FSR 3 (chosen in F1), 2x at most", "Generación de cuadros: FSR 3 de AMD (elegida en F1), hasta 2x")),
        ("FSR 3 FRAME GEN NEEDS DLSS UPSCALING (ON)", L3("O FSR 3 precisa do DLSS ligado", "FSR 3 frame generation needs DLSS upscaling on", "El FSR 3 necesita el DLSS activado")),
        ("FRAME GEN OFF: FSR 3 NEEDS DLSS UPSCALING ON", L3("Geração de quadros desligada: o FSR 3 precisa do DLSS ligado", "Frame generation off: FSR 3 needs DLSS upscaling on", "Generación de cuadros desactivada: el FSR 3 necesita el DLSS activado")),
        ("NVIDIA DLSS FILES NOT FOUND (SIXMOON_STREAMLINE_DIR)", L3("Os arquivos de DLSS da NVIDIA não foram encontrados", "NVIDIA's DLSS files were not found", "No se encontraron los archivos de DLSS de NVIDIA")),
        ("THIS CARD HAS NO DLSS UPSCALING", L3("Esta placa não tem DLSS", "This card has no DLSS upscaling", "Esta tarjeta no tiene DLSS")),
        ("DLSS UPSCALING IS OFF: TURN IT ON IN F1 > DLSS", L3("O DLSS está desligado: ligue em F1, IMAGEM, DLSS", "DLSS upscaling is off: turn it on in F1, PICTURE, DLSS", "El DLSS está desactivado: actívalo en F1, IMAGEN, DLSS")),
        ("FRAME GEN OFF: AMD FSR 3 FILES NOT FOUND", L3("Geração de quadros desligada: os arquivos do FSR 3 da AMD não foram encontrados", "Frame generation off: AMD's FSR 3 files were not found", "Generación de cuadros desactivada: no se encontraron los archivos de FSR 3 de AMD")),
        ("(AMD FIDELITYFX DLLS, SIXMOON_FIDELITYFX_DIR)", L3("(as DLLs FidelityFX da AMD)", "(AMD's FidelityFX DLLs)", "(las DLL FidelityFX de AMD)")),
        ("F1 > FRAME GEN TYPE > FSR 3 GIVES 2X ON THIS CARD", L3("F1, IMAGEM, Tipo de geração, FSR 3: dá 2x nesta placa", "F1, PICTURE, Frame gen type, FSR 3: gives 2x on this card", "F1, IMAGEN, Tipo de generación, FSR 3: da 2x en esta tarjeta")),
        ("FRAME GEN: DLSS DID NOT START (SEE THE LOG)", L3("Geração de quadros: o DLSS não iniciou (veja o log)", "Frame generation: DLSS did not start (see the log)", "Generación de cuadros: el DLSS no arrancó (mira el log)")),
    ];
    LINES.iter().find(|(english, _)| *english == line).map_or_else(|| line.to_owned(), |(_, t)| t.get(lang).to_owned())
}

/// The start's notice lines for the warm-up start ([`warmup_seconds`]).
pub(crate) fn warmup_notice(seconds: u64) -> Vec<String> {
    match lang() {
        Lang::Pt => vec![
            "PRIMEIRA VEZ DESTA VERSAO: UM AQUECIMENTO UNICO".to_owned(),
            format!("O JOGO REINICIA SOZINHO {seconds} SEGUNDOS DEPOIS DE"),
            "ENTRAR NO JOGO (APERTE A NA TELA DE TITULO)".to_owned(),
            "ACONTECE UMA VEZ POR VERSAO NOVA, E E NECESSARIO:".to_owned(),
            "SEM ISSO A PRIMEIRA VEZ FICA EM UNS 14 FPS".to_owned(),
            String::new(),
        ],
        Lang::Es => vec![
            "PRIMERA VEZ DE ESTA VERSION: UN CALENTAMIENTO UNICO".to_owned(),
            format!("EL JUEGO SE REINICIA SOLO {seconds} SEGUNDOS DESPUES DE"),
            "ENTRAR AL JUEGO (PULSA A EN LA PANTALLA DE TITULO)".to_owned(),
            "PASA UNA VEZ POR VERSION NUEVA, Y ES NECESARIO:".to_owned(),
            "SIN ESTO LA PRIMERA VEZ QUEDA EN UNOS 14 FPS".to_owned(),
            String::new(),
        ],
        Lang::En => vec![
            "FIRST START OF THIS VERSION: A ONE-TIME WARM-UP".to_owned(),
            format!("THE GAME RESTARTS BY ITSELF {seconds} SECONDS AFTER IT"),
            "LOADS INTO THE GAME (PRESS A AT THE TITLE SCREEN)".to_owned(),
            "THIS HAPPENS ONCE PER NEW VERSION, AND IS NEEDED:".to_owned(),
            "WITHOUT IT THE FIRST RUN STAYS AT ABOUT 14 FPS".to_owned(),
            String::new(),
        ],
    }
}

/// Starts `command_line` in a console window of its own, with that console's input and output.
/// (`std::process::Command` always hands its child this process's standard handles: the restarted
/// launcher then wrote into the old launcher's pipe and log, not its own window, and kept the old
/// launcher waiting on that pipe.)
fn new_console(command_line: &str) -> std::io::Result<()> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{CREATE_NEW_CONSOLE, CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW};
    let mut line: Vec<u16> = command_line.encode_utf16().chain(Some(0)).collect();
    // SAFETY: plain structs, zero is their empty value.
    let mut startup: STARTUPINFOW = unsafe { std::mem::zeroed() };
    startup.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
    let mut process: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: `line` is a writable, terminated UTF-16 string; no handles inherited; this
    // process's environment and folder.
    let made = unsafe {
        CreateProcessW(
            std::ptr::null(),
            line.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            CREATE_NEW_CONSOLE,
            std::ptr::null(),
            std::ptr::null(),
            &startup,
            &mut process,
        )
    };
    if made == 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: the two handles CreateProcessW gave, closed once.
    unsafe {
        CloseHandle(process.hThread);
        CloseHandle(process.hProcess);
    }
    Ok(())
}

/// Draws in a frame from which the warm-up's time counts: the game's scenes
/// (loading into the world: about 300, in the world: thousands), not its
/// title screen and menus (about 10).
const SCENE_DRAWS: u64 = 100;

/// Whether a change of `item` shows at once. Frame generation does when this run started with
/// it ready (the launcher asks for that whenever Streamline is there).
fn live(item: &Item) -> bool {
    item.live || (item.var == "SIXMOON_MENU_FRAMEGEN" && crate::streamline::framegen_live())
}

/// Whether the frame-rate line is shown at the top while the menu is closed
/// (`SIXMOON_FPS_LINE=1`: yes, off by default; the menu changes it).
fn fps_line_on() -> &'static AtomicBool {
    static ON: OnceLock<AtomicBool> = OnceLock::new();
    ON.get_or_init(|| AtomicBool::new(std::env::var_os("SIXMOON_FPS_LINE").is_some_and(|v| v == "1")))
}

/// That line: the frames rendered a second and, while frame generation shows more, those shown.
fn fps_line() -> Option<String> {
    if !fps_line_on().load(Ordering::Relaxed) {
        return None;
    }
    // The stats panel has that corner (F3), and says the same.
    if super::panel::shown().load(Ordering::Relaxed) {
        return None;
    }
    let fps = f64::from(super::METER_FPS_TENTHS.load(Ordering::Relaxed)) / 10.0;
    if fps <= 0.0 {
        return None;
    }
    Some(match crate::streamline::shown_per_frame() {
        1 => format!("FPS {fps:.0}"),
        per => format!("FPS {fps:.0}   FG {:.0}", fps * f64::from(per)),
    })
}

/// The index of `value` among the item's values (an unknown value: shown as
/// itself, at the end).
fn index_of(item: &Item, value: &str) -> Option<usize> {
    item.values.iter().position(|(v, _)| *v == value)
}

/// The settings that only NVIDIA's cards can use: DLSS and its model.
fn needs_nvidia(item: &Item) -> bool {
    matches!(item.var, "SIXMOON_MENU_DLSS" | "SIXMOON_DLSS_PRESET")
}

/// Whether the graphics card is NVIDIA's (DLSS needs an RTX one, which
/// Streamline checks at the start). A card whose name is not known counts as
/// one: nothing is held back for want of a name.
fn nvidia_card() -> bool {
    static NVIDIA: OnceLock<bool> = OnceLock::new();
    *NVIDIA.get_or_init(|| crate::streamline::adapter_name().is_none_or(|n| n.to_ascii_uppercase().contains("NVIDIA")))
}

/// What the menu shows for `value`: its label, an unknown value as itself,
/// and a value the launcher did not set (a start without the launcher) as
/// "not set" rather than a blank.
fn shown_value(item: &Item, value: &str, lang: Lang) -> String {
    if needs_nvidia(item) && !nvidia_card() {
        return T.dlss_unavailable.get(lang).to_owned();
    }
    match index_of(item, value) {
        Some(i) => item.values[i].1.get(lang).to_owned(),
        None if value.is_empty() => T.not_set.get(lang).to_owned(),
        None => value.to_owned(),
    }
}

/// A key pressed for the menu by other means (a pad, through the input
/// module): virtual-key codes as the keyboard's.
pub(crate) fn press(vk: u16) {
    keys().lock().unwrap_or_else(|e| e.into_inner()).push(vk);
}

/// Keys pressed, gathered on a thread of their own every 10 ms: a frame
/// lasts 50 ms and more, and a short press would fall between two frames.
/// While set, the key thread reports the next key or mouse button pressed as
/// `CAPTURED | vk` (a binding being changed) instead of the watched keys.
static CAPTURE: AtomicBool = AtomicBool::new(false);
const CAPTURED: u16 = 0x1000;

fn keys() -> &'static Mutex<Vec<u16>> {
    static KEYS: OnceLock<Mutex<Vec<u16>>> = OnceLock::new();
    KEYS.get_or_init(|| {
        let _ = std::thread::Builder::new().name("settings menu keys".into()).spawn(|| {
            const WATCHED: [u16; 11] = [VK_F1, VK_UP, VK_DOWN, VK_LEFT, VK_RIGHT, VK_RETURN, VK_ESCAPE, VK_TAB, VK_PRIOR, VK_NEXT, VK_LBUTTON];
            let mut was = [false; WATCHED.len()];
            let mut all_was = [false; 256];
            loop {
                std::thread::sleep(Duration::from_millis(10));
                let mut process = 0;
                // SAFETY: plain queries; room for the answer.
                unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut process) };
                let ours = process == std::process::id();
                let capturing = CAPTURE.load(Ordering::Relaxed);
                if capturing {
                    // Every key and mouse button (not the generic Shift/Ctrl/Alt, which the
                    // left/right ones stand for; not F1, the menu's own).
                    for vk in 1..=0xFE_u8 {
                        // SAFETY: a plain query.
                        let down = ours && unsafe { GetAsyncKeyState(i32::from(vk)) } < 0;
                        let skip = matches!(vk, 3 | 7 | 0x0A..=0x0C | 0x10..=0x12 | 0x70);
                        if down && !all_was[vk as usize] && !skip {
                            keys().lock().unwrap_or_else(|e| e.into_inner()).push(CAPTURED | u16::from(vk));
                            CAPTURE.store(false, Ordering::Relaxed);
                        }
                        all_was[vk as usize] = down;
                    }
                }
                for (i, &vk) in WATCHED.iter().enumerate() {
                    // SAFETY: a plain query.
                    let down = ours && unsafe { GetAsyncKeyState(i32::from(vk)) } < 0;
                    if down && !was[i] && !capturing {
                        keys().lock().unwrap_or_else(|e| e.into_inner()).push(vk);
                    }
                    was[i] = down;
                }
                if !capturing {
                    for vk in 1..=0xFE_u8 {
                        // SAFETY: a plain query.
                        all_was[vk as usize] = ours && unsafe { GetAsyncKeyState(i32::from(vk)) } < 0;
                    }
                }
            }
        });
        Mutex::new(Vec::new())
    })
}

/// A row of the controls: a key the layer binds to the stand-in pad's action
/// (`action`: an index into [`ACTIONS`], which the player may rebind), or a
/// fixed part (`action` none: `key` names it).
struct Key {
    key: &'static str,
    action: Option<usize>,
    what: L3,
}

const fn key(key: &'static str, pt: &'static str, en: &'static str, es: &'static str) -> Key {
    Key { key, action: None, what: L3(pt, en, es) }
}

const fn bind(action: usize, pt: &'static str, en: &'static str, es: &'static str) -> Key {
    Key { key: "", action: Some(action), what: L3(pt, en, es) }
}

/// The stand-in pad's actions and their default keys: the same list, in the
/// same order, as `sixmoon-hle`'s `gameinput::ACTIONS` (`SIXMOON_KEY_<name>`).
const ACTIONS: [(&str, u8); 27] = [
    ("MENU", 0x1B), ("VIEW", b'M'), ("A", 0x20), ("B", 0xA2), ("X", b'R'), ("Y", b'F'),
    ("UP", 0x26), ("DOWN", 0x28), ("LEFT", 0x25), ("RIGHT", 0x27),
    ("LB", 0x09), ("RB", b'Q'), ("L3", 0xA0), ("R3", b'C'),
    ("LT", 0x02), ("RT", 0x01),
    ("LX_MINUS", b'A'), ("LX_PLUS", b'D'), ("LY_PLUS", b'W'), ("LY_MINUS", b'S'),
    ("RX_MINUS", b'J'), ("RX_PLUS", b'L'), ("RY_PLUS", b'I'), ("RY_MINUS", b'K'),
    ("AIM_A", b'E'), ("AIM_Y", b'R'), ("AIM_X", b'F'),
];

/// The key bound to `action` now: the environment's (`SIXMOON_KEY_*`), else the default.
fn bound(action: usize) -> u8 {
    let (name, default) = ACTIONS[action];
    std::env::var(format!("SIXMOON_KEY_{name}")).ok().and_then(|v| v.trim().parse::<u8>().ok()).filter(|v| *v != 0).unwrap_or(default)
}

/// What the key `vk` is called (Windows' own name in the system's language,
/// the mouse's buttons ours), upper case.
fn key_name(vk: u8, lang: Lang) -> String {
    match vk {
        1 | 2 | 4 | 5 | 6 => return T.mouse_buttons[match vk { 1 => 0, 2 => 1, 4 => 2, 5 => 3, _ => 4 }].get(lang).to_owned(),
        _ => {}
    }
    // SAFETY: plain queries; room for the name.
    let name = unsafe {
        let scan = MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC_EX);
        let extended = if scan & 0xFF00 == 0xE000 { 1 << 24 } else { 0 };
        let mut buffer = [0u16; 64];
        let n = GetKeyNameTextW((((scan & 0xFF) << 16) | extended) as i32, buffer.as_mut_ptr(), buffer.len() as i32);
        String::from_utf16_lossy(&buffer[..n.max(0) as usize])
    };
    if name.trim().is_empty() { format!("VK {vk:02X}") } else { name.to_uppercase() }
}

/// The controls, by section: the stand-in pad's bindings ([`ACTIONS`]) and
/// the fixed parts (`sixmoon-hle`'s `gameinput`: `fallback`, mouse look).
#[rustfmt::skip]
const CONTROLS: &[(L3, &[Key])] = &[
    (L3("MOVIMENTO", "MOVEMENT", "MOVIMIENTO"), &[
        bind(18, "Andar para frente (stick esquerdo)", "Walk forward (left stick)", "Andar adelante (stick izquierdo)"),
        bind(19, "Andar para trás", "Walk back", "Andar atrás"),
        bind(16, "Andar para a esquerda", "Walk left", "Andar a la izquierda"),
        bind(17, "Andar para a direita", "Walk right", "Andar a la derecha"),
        bind(12, "Correr (L3; no carro, buzina)", "Run (L3; in a car, the horn)", "Correr (L3; en el coche, bocina)"),
        bind(2, "Pular / escalar (botão A; no carro, freio de mão)", "Jump / climb (A button; in a car, the handbrake)", "Saltar / escalar (botón A; en el coche, freno de mano)"),
        bind(3, "Agachar (botão B)", "Crouch (B button)", "Agacharse (botón B)"),
    ]),
    (L3("CÂMERA E MIRA", "CAMERA AND AIM", "CÁMARA Y PUNTERÍA"), &[
        key("MOUSE", "Girar a câmera (stick direito), com Mouse na câmera ligado", "Turn the camera (right stick), with mouse look on", "Girar la cámara (stick derecho), con ratón en la cámara"),
        bind(22, "Câmera para cima", "Camera up", "Cámara arriba"),
        bind(23, "Câmera para baixo", "Camera down", "Cámara abajo"),
        bind(20, "Câmera para a esquerda", "Camera left", "Cámara a la izquierda"),
        bind(21, "Câmera para a direita", "Camera right", "Cámara a la derecha"),
        bind(15, "Atirar (gatilho direito, RT)", "Fire (right trigger, RT)", "Disparar (gatillo derecho, RT)"),
        bind(14, "Mirar / interagir (gatilho esquerdo, LT)", "Aim / interact (left trigger, LT)", "Apuntar / interactuar (gatillo izquierdo, LT)"),
        bind(13, "Olhar para trás (R3)", "Look behind (R3)", "Mirar atrás (R3)"),
        bind(1, "Mapa (botão View)", "Map (View button)", "Mapa (botón View)"),
    ]),
    (L3("MIRANDO EM ALGUÉM (BOTÃO DIREITO)", "AIMING AT SOMEONE (RIGHT BUTTON)", "APUNTANDO A ALGUIEN (BOTÓN DERECHO)"), &[
        bind(24, "Opção do botão A (falar e outras)", "The A button's option (talk and others)", "Opción del botón A (hablar y otras)"),
        bind(25, "Opção do botão Y", "The Y button's option", "Opción del botón Y"),
        bind(26, "Opção do botão X", "The X button's option", "Opción del botón X"),
    ]),
    (L3("AÇÕES", "ACTIONS", "ACCIONES"), &[
        bind(5, "Interagir / entrar e sair do veículo (botão Y)", "Interact / enter and leave a vehicle (Y button)", "Interactuar / entrar y salir del vehículo (botón Y)"),
        bind(4, "Soco / golpe (botão X)", "Punch / melee (X button)", "Puñetazo / golpe (botón X)"),
        bind(11, "Cobertura (RB; no carro, atirar)", "Cover (RB; in a car, shoot)", "Cobertura (RB; en el coche, disparar)"),
        bind(10, "Armas e itens / guardar a arma (LB)", "Loadout / holster (LB)", "Armas y objetos / guardar el arma (LB)"),
    ]),
    (L3("MENUS", "MENUS", "MENÚS"), &[
        bind(0, "Pausa (botão Menu)", "Pause (Menu button)", "Pausa (botón Menú)"),
        bind(6, "Celular (direcional para cima)", "Phone (d-pad up)", "Teléfono (cruceta arriba)"),
        bind(7, "Objetivo e HUD (direcional para baixo)", "Objective and HUD (d-pad down)", "Objetivo y HUD (cruceta abajo)"),
        bind(8, "Rádio / menu do carro (direcional para a esquerda)", "Radio / car menu (d-pad left)", "Radio / menú del coche (cruceta izquierda)"),
        bind(9, "Parceiro (direcional para a direita)", "Partner (d-pad right)", "Compañero (cruceta derecha)"),
        key("ENTER / BACKSPACE", "Sempre A e B também, para os menus do jogo", "Always A and B too, for the game's menus", "Siempre A y B también, para los menús del juego"),
        key("F1", "Este menu", "This menu", "Este menú"),
        key("F3", "Painel de números da camada", "The layer's stats panel", "Panel de números de la capa"),
    ]),
];

/// The rows of a tab: the items in it, then the controls (in that tab) or
/// the actions (in the last tab).
fn rows_of(tab: usize) -> Vec<Row> {
    let mut rows: Vec<Row> = ITEMS.iter().enumerate().filter(|(_, i)| i.tab == tab).map(|(i, _)| Row::Item(i)).collect();
    if tab == CONTROLS_TAB {
        for (section, (_, keys)) in CONTROLS.iter().enumerate() {
            rows.push(Row::Head(section));
            rows.extend((0..keys.len()).map(|k| Row::Key(section, k)));
        }
    }
    if tab == ACTIONS_TAB {
        rows.extend((0..T.actions.len()).map(Row::Action));
    }
    rows
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Row {
    Item(usize),
    Action(usize),
    /// A section heading of the controls (not picked).
    Head(usize),
    /// A key of section `.0`, number `.1`.
    Key(usize, usize),
}

impl Row {
    fn pickable(self) -> bool {
        !matches!(self, Row::Head(_))
    }
}

/// The next pickable row from `at` in direction `step` (+1 / -1), wrapping.
fn step_rows(rows: &[Row], at: usize, step: isize) -> usize {
    let n = rows.len();
    if n == 0 {
        return 0;
    }
    let mut i = at;
    for _ in 0..n {
        i = (i as isize + step).rem_euclid(n as isize) as usize;
        if rows[i].pickable() {
            return i;
        }
    }
    at
}

/// What a click on a part of the painted menu does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Click {
    Tab(usize),
    Row(usize),
    Less(usize),
    More(usize),
    Save,
    Yes,
    No,
}

/// A part of the painted menu that takes a click: its box in canvas pixels.
#[derive(Clone, Copy, Debug)]
struct Hit {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    click: Click,
}

impl Hit {
    fn holds(&self, (px, py): (i32, i32)) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

/// The mouse pointer in the picture's pixels (`canvas`: its size), while our
/// window is the foreground one: the window's client pixels scaled, since the
/// picture may be larger or smaller than the window (a 4K picture in a 1440p
/// window).
fn pointer(canvas: (u32, u32)) -> Option<(i32, i32)> {
    let mut process = 0;
    let mut point = POINT { x: 0, y: 0 };
    let mut client = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // SAFETY: plain queries; room for the answers.
    unsafe {
        let window = GetForegroundWindow();
        GetWindowThreadProcessId(window, &mut process);
        if process != std::process::id()
            || GetCursorPos(&mut point) == 0
            || ScreenToClient(window, &mut point) == 0
            || GetClientRect(window, &mut client) == 0
        {
            return None;
        }
    }
    let (cw, ch) = ((client.right - client.left).max(1), (client.bottom - client.top).max(1));
    Some((
        (i64::from(point.x) * i64::from(canvas.0) / i64::from(cw)) as i32,
        (i64::from(point.y) * i64::from(canvas.1) / i64::from(ch)) as i32,
    ))
}

/// Whether the system's pointer is hidden (the mouse captured: mouse look or
/// `SIXMOON_MOUSE_CAPTURE=1`), so the menu draws one of its own.
fn pointer_hidden() -> bool {
    get("SIXMOON_MOUSE_CAPTURE") == "1" || get("SIXMOON_MOUSE_LOOK").trim().parse::<f32>().is_ok_and(|v| v > 0.0)
}

// ---- colours of the game's menus ----
const PANEL: Rgba = Rgba(42, 26, 60, 236);
const PANEL_DARK: Rgba = Rgba(26, 16, 38, 236);
const WHITE: Rgba = Rgba(255, 255, 255, 255);
const DIM: Rgba = Rgba(214, 200, 228, 255);
const INK: Rgba = Rgba(34, 22, 48, 255);
const PINK: Rgba = Rgba(243, 93, 170, 255);
const TAB_OFF: Rgba = Rgba(255, 255, 255, 48);
const TAB_OVER: Rgba = Rgba(255, 255, 255, 110);
const BAR: Rgba = Rgba(255, 255, 255, 230);
const KEYCAP: Rgba = Rgba(255, 255, 255, 255);

/// The menu of a presenter.
pub(super) struct Menu {
    /// The values chosen, by item (as at start until changed).
    values: Vec<String>,
    /// The values as last saved (a change since then is marked), and as this run started
    /// (a change since then that is not live needs a restart).
    started: Vec<String>,
    at_start: Vec<String>,
    /// The tab shown and the row picked in it.
    tab: usize,
    at: usize,
    note: String,
    changed: bool,
    /// What the canvas holds: the frame-rate line, or (none) the menu; and when
    /// the line was last painted (it changes at most twice a second: a paint is
    /// a whole picture uploaded).
    painted: Option<String>,
    line_at: Option<std::time::Instant>,
    overlay: Option<Overlay>,
    canvas: Option<Canvas>,
    failed: bool,
    /// The clickable parts of the last paint, and where the pointer was last seen.
    hits: Vec<Hit>,
    pointer: Option<(i32, i32)>,
    /// Where the pointer was drawn while the menu is closed (the mouse's menu mode).
    cursor_painted: Option<(i32, i32)>,
    /// The start's notice (the card, the frame generation, the warm-up), its lines and when it
    /// was first shown, and whether the canvas holds it.
    notice: Vec<String>,
    notice_since: Option<std::time::Instant>,
    notice_painted: bool,
    /// The question "restart now?" is shown (after a save that needs one).
    asking: bool,
    /// The question at the start "preload the shaders?" is shown, or was asked already.
    asking_preload: bool,
    /// The question asks for a preload again: the pipelines outgrew the
    /// last one ([`crate::shader_cache::preload_outgrown`]).
    preload_again: bool,
    preload_asked: bool,
    /// The recommended settings are shown (asked at the first start, before the preload), or were already.
    asking_recommend: bool,
    recommend_asked: bool,
    pc: Option<Pc>,
    /// The binding being changed (an index into `ACTIONS`): the next key pressed takes it.
    capturing: Option<usize>,
    /// Bindings changed in this run, saved with the settings.
    bindings: Vec<(String, String)>,
}

impl Menu {
    pub(super) fn new() -> Menu {
        // Start the key thread now: F1 must be seen while the menu is closed.
        let _ = keys();
        // `SIXMOON_MENU_OPEN=1`: shown from the start (to look at it in a run nobody presses keys in).
        if std::env::var_os("SIXMOON_MENU_OPEN").is_some_and(|v| v == "1") {
            crate::SETTINGS_MENU_OPEN.store(true, Ordering::Relaxed);
        }
        let values: Vec<String> = ITEMS.iter().map(|i| get(i.var)).collect();
        let notice = start_notice();
        Menu { started: values.clone(), at_start: values.clone(), values, tab: 0, at: 0, note: String::new(), changed: true, painted: None, line_at: None, overlay: None, canvas: None, failed: false, hits: Vec::new(), pointer: None, cursor_painted: None, notice, notice_since: None, notice_painted: false, asking: false, asking_preload: false, preload_again: false, preload_asked: false, asking_recommend: false, recommend_asked: false, pc: None, capturing: None, bindings: Vec::new() }
    }

    fn open() -> bool {
        crate::SETTINGS_MENU_OPEN.load(Ordering::Relaxed)
    }

    /// The picture's size (the canvas's; the window's client area is scaled to it).
    fn size(&self) -> (u32, u32) {
        self.canvas.as_ref().map_or((1, 1), |c| (c.w, c.h))
    }

    /// Changes item `i` by `step` (+1 / -1) through its values.
    fn change(&mut self, i: usize, step: isize) {
        let item = &ITEMS[i];
        if needs_nvidia(item) && !nvidia_card() {
            self.note = T.dlss_nvidia_only.get(lang()).to_owned();
            return;
        }
        let n = item.values.len() as isize;
        let now = index_of(item, &self.values[i]).map_or(-1, |x| x as isize);
        let next = if now < 0 { if step > 0 { 0 } else { n - 1 } } else { (now + step).rem_euclid(n) };
        self.values[i] = item.values[next as usize].0.to_owned();
        if live(item) {
            self.apply_live(i);
        }
        self.note.clear();
    }

    /// A setting the build reads at each use: changed in this run's environment at once.
    fn apply_live(&self, i: usize) {
        let (var, value) = (ITEMS[i].var, &self.values[i]);
        // SAFETY: the variables changed here are read by this build with
        // std::env::var at each use; Windows' environment block is locked by
        // the process heap's routines, and std holds its own lock.
        unsafe {
            if value.is_empty() {
                std::env::remove_var(var);
            } else {
                std::env::set_var(var, value);
            }
        }
        match var {
            // Off (0) or the frames shown for each one rendered, from the next present on.
            "SIXMOON_MENU_FRAMEGEN" => crate::streamline::set_framegen(value.parse().unwrap_or(0)),
            "SIXMOON_FPS_LINE" => fps_line_on().store(value != "0", Ordering::Relaxed),
            "SIXMOON_PANEL" => super::panel::shown().store(value == "1", Ordering::Relaxed),
            // The languages: the menu paints itself again in its own.
            LANG_VAR | UI_LANG_VAR => {}
            _ => {}
        }
    }

    /// Writes the changed values over those in the settings file.
    fn save(&mut self) -> bool {
        let Some(path) = settings_file() else {
            self.note = T.no_folder.get(lang()).to_owned();
            return false;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let mut kept: Vec<(String, String)> = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.split_once('=').map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned())))
            .filter(|(k, _)| k.starts_with("SIXMOON_"))
            .collect();
        for (i, item) in ITEMS.iter().enumerate() {
            if self.values[i] == self.started[i] {
                continue;
            }
            kept.retain(|(k, _)| k != item.var);
            kept.push((item.var.to_owned(), self.values[i].clone()));
        }
        for (var, value) in &self.bindings {
            kept.retain(|(k, _)| k != var);
            kept.push((var.clone(), value.clone()));
        }
        let mut text = String::from("# Saved by the F1 menu; applied over the play settings at every start (an empty value: unset).\r\n");
        for (k, v) in &kept {
            text.push_str(&format!("{k}={v}\r\n"));
        }
        match std::fs::write(&path, text) {
            Ok(()) => {
                tracing::info!(path = %path.display(), "settings menu: saved");
                self.started = self.values.clone();
                self.note = if std::env::var_os("SIXMOON_MENU_FILE").is_some() {
                    T.saved_next.get(lang())
                } else {
                    // Started some other way (a script, another launcher): the file `sixmoon play`
                    // reads at every start, which this start did not.
                    T.saved_when_exe.get(lang())
                }
                .to_owned();
                true
            }
            Err(e) => {
                tracing::warn!(error = %e, "settings menu: not saved");
                self.note = T.not_saved.get(lang()).to_owned();
                false
            }
        }
    }

    /// Saves what changed, then closes the title's window as its close button does.
    fn quit(&mut self) {
        if self.values != self.started || !self.bindings.is_empty() {
            self.save();
        }
        tracing::info!("settings menu: quit the game");
        crate::SETTINGS_MENU_OPEN.store(false, Ordering::Relaxed);
        if !super::close_title_window() {
            tracing::warn!("settings menu: no window of the game to close");
        }
    }

    /// Starts the launcher again in a new console, a few seconds on, and ends this run.
    /// `preload`: the launcher makes every shader first (`SIXMOON_PRELOAD=1`, for that start alone).
    fn restart(&mut self, preload: bool) {
        let Some(play) = std::env::var_os("SIXMOON_MENU_PLAY") else {
            self.note = T.saved_start_yourself.get(lang()).to_owned();
            return;
        };
        let play = play.to_string_lossy().replace('\'', "''");
        let args = get("SIXMOON_MENU_ARGS");
        // The preload is asked by SIXMOON_PRELOAD=1, which both launchers read (sixmoon.exe's is
        // `--preload`, the script's `-Preload`: the script's flag given to sixmoon.exe was refused,
        // and the window closed before it could be read, 2026-11-27). A launcher that fails keeps
        // its window until Enter.
        let command = format!(
            "Start-Sleep 3; {}& '{play}' {args}; if ($LASTEXITCODE) {{ Read-Host 'The start failed (see above). Press Enter to close this window' }}",
            if preload { "$env:SIXMOON_PRELOAD='1'; " } else { "" }
        );
        match new_console(&format!("powershell.exe -NoProfile -ExecutionPolicy Bypass -Command \"{}\"", command.replace('"', "\\\""))) {
            Ok(()) => {
                tracing::info!(command, preload, "settings menu: restarting");
                // Ended at once: std::process::exit runs the DLLs' unloading, which with
                // Streamline loaded did not come back (a windowless leftover process).
                // SAFETY: this process, with nothing of its own left to save.
                unsafe {
                    use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
                    TerminateProcess(GetCurrentProcess(), 0);
                }
                std::process::exit(0);
            }
            Err(e) => {
                tracing::warn!(error = %e, "settings menu: restart failed");
                self.note = T.restart_failed.get(lang()).to_owned();
            }
        }
    }

    /// The warm-up start ([`warmup_seconds`]): once the game has drawn whole
    /// scenes for that long, this exe is marked as warmed up
    /// (`SIXMOON_WARMUP_MARK`) and the game starts again. The time counts
    /// from the first frame of [`SCENE_DRAWS`] draws or more, not from the
    /// start: a player who waited on the title screen ("press A", about ten
    /// draws a frame) was restarted after 20 seconds and still had the 14 fps
    /// first run after it (2026-11-27).
    fn warmup(&mut self) {
        static BEGAN: OnceLock<std::time::Instant> = OnceLock::new();
        static DONE: AtomicBool = AtomicBool::new(false);
        static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let Some(seconds) = warmup_seconds() else { return };
        if DONE.load(Ordering::Relaxed) {
            return;
        }
        // Not while a question of the start is up, or about to be (they come first).
        if self.asking_recommend || self.asking_preload || !self.recommend_asked || !self.preload_asked || Self::open() {
            return;
        }
        let ever = crate::list::draws_ever();
        let this_frame = ever.saturating_sub(LAST.swap(ever, Ordering::Relaxed));
        if BEGAN.get().is_none() && this_frame < SCENE_DRAWS {
            return;
        }
        if BEGAN.get_or_init(std::time::Instant::now).elapsed() < Duration::from_secs(seconds) {
            return;
        }
        DONE.store(true, Ordering::Relaxed);
        let mark = std::path::PathBuf::from(get("SIXMOON_WARMUP_MARK"));
        if !mark.as_os_str().is_empty() {
            if let Some(dir) = mark.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(&mark, "this sixmoon.exe was warmed up (its first start, then a restart)\r\n");
        }
        tracing::info!(seconds, mark = %mark.display(), "first start of this sixmoon.exe: warmed up; the game starts again");
        self.restart(false);
    }

    /// Removes the settings file: the launcher's own settings at the next start.
    fn reset(&mut self) {
        if let Some(path) = settings_file() {
            let _ = std::fs::remove_file(path);
        }
        self.note = T.reset_done.get(lang()).to_owned();
    }

    /// Changes a setting and saves it at once: many players changed settings and closed the
    /// menu without the save lines, and lost them. The save lines stay (and restart, preload).
    fn change_and_save(&mut self, i: usize, step: isize) {
        self.change(i, step);
        if self.save() && live(&ITEMS[i]) {
            self.note = T.saved_now.get(lang()).to_owned();
        }
    }

    /// A frame was presented: the keys pressed and the mouse moved since the last one.
    pub(super) fn frame(&mut self) {
        self.warmup();
        self.maybe_ask_recommend();
        self.maybe_ask_preload();
        let pressed = std::mem::take(&mut *keys().lock().unwrap_or_else(|e| e.into_inner()));
        for vk in pressed {
            let open = Self::open();
            if let Some(action) = self.capturing {
                if vk & CAPTURED != 0 {
                    let key = (vk & 0xFF) as u8;
                    if u16::from(key) != VK_ESCAPE {
                        self.bind(action, key);
                    }
                    self.capturing = None;
                    CAPTURE.store(false, Ordering::Relaxed);
                }
                self.changed = true;
                continue;
            }
            if vk & CAPTURED != 0 {
                continue;
            }
            if open && self.asking_recommend {
                match vk {
                    VK_RETURN => self.answer_recommend(true),
                    VK_ESCAPE | VK_F1 => self.answer_recommend(false),
                    VK_LBUTTON => {
                        if let Some(p) = pointer(self.size()) {
                            self.pointer = Some(p);
                            match self.hits.iter().find(|h| h.holds(p)).map(|h| h.click) {
                                Some(Click::Yes) => self.answer_recommend(true),
                                Some(Click::No) => self.answer_recommend(false),
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
                self.changed = true;
                continue;
            }
            if open && self.asking_preload {
                match vk {
                    VK_RETURN => self.answer_preload(true),
                    VK_ESCAPE | VK_F1 => self.answer_preload(false),
                    VK_LBUTTON => {
                        if let Some(p) = pointer(self.size()) {
                            self.pointer = Some(p);
                            match self.hits.iter().find(|h| h.holds(p)).map(|h| h.click) {
                                Some(Click::Yes) => self.answer_preload(true),
                                Some(Click::No) => self.answer_preload(false),
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
                self.changed = true;
                continue;
            }
            if open && self.asking {
                match vk {
                    VK_RETURN => self.click(Click::Yes),
                    VK_ESCAPE | VK_F1 => self.click(Click::No),
                    VK_LBUTTON => {
                        if let Some(p) = pointer(self.size()) {
                            self.pointer = Some(p);
                            if let Some(click) = self.hits.iter().find(|h| h.holds(p)).map(|h| h.click) {
                                if matches!(click, Click::Yes | Click::No) {
                                    self.click(click);
                                }
                            }
                        }
                    }
                    _ => {}
                }
                self.changed = true;
                continue;
            }
            if vk == VK_F1 || (open && vk == VK_ESCAPE) {
                crate::SETTINGS_MENU_OPEN.store(!open && vk == VK_F1, Ordering::Relaxed);
                self.note.clear();
                self.changed = true;
                continue;
            }
            if !open {
                continue;
            }
            if vk == VK_LBUTTON {
                if let Some(p) = pointer(self.size()) {
                    self.pointer = Some(p);
                    if let Some(click) = self.hits.iter().find(|h| h.holds(p)).map(|h| h.click) {
                        self.click(click);
                    }
                }
                self.changed = true;
                continue;
            }
            self.key(vk);
            self.changed = true;
        }
        // The wheel moves the pick.
        let notches = crate::MENU_WHEEL.swap(0, Ordering::Relaxed);
        if Self::open() && notches != 0 && !self.asking && self.capturing.is_none() {
            let rows = rows_of(self.tab);
            for _ in 0..notches.unsigned_abs().min(10) {
                self.at = step_rows(&rows, self.at, if notches > 0 { -1 } else { 1 });
            }
            self.changed = true;
        }
        // The pointer: the row under it is the one picked.
        if Self::open() {
            let p = pointer(self.size());
            if p != self.pointer {
                self.pointer = p;
                if let Some(p) = p {
                    if let Some(Click::Row(n)) = self.hits.iter().find(|h| h.holds(p)).map(|h| h.click) {
                        if rows_of(self.tab).get(n).is_some_and(|r| r.pickable()) {
                            self.at = n;
                        }
                    }
                }
                self.changed = true;
            }
        }
    }

    /// Asks once, a few seconds after the start, whether to translate every
    /// shader ahead, when that was neither done nor declined for these
    /// settings ([`crate::shader_cache::preload_marks`]), and the launcher is
    /// there to start the preload (`SIXMOON_MENU_PLAY`). Not on the warm-up
    /// start, which restarts by itself.
    fn maybe_ask_preload(&mut self) {
        static BEGAN: OnceLock<std::time::Instant> = OnceLock::new();
        if self.preload_asked || !self.recommend_asked || self.asking_recommend {
            return;
        }
        if BEGAN.get_or_init(std::time::Instant::now).elapsed() < Duration::from_secs(4) {
            return;
        }
        self.preload_asked = true;
        if get("SIXMOON_MENU_PLAY").is_empty() || get("SIXMOON_PRELOAD_ASK") == "0" {
            return;
        }
        let Some((done, declined)) = crate::shader_cache::preload_marks() else { return };
        // A mark that notes fewer pipelines than the title has shown since asks again.
        let now = known_pipelines_bytes();
        let noted = |mark: &std::path::Path| {
            std::fs::read_to_string(mark).ok().map(|t| crate::shader_cache::preload_mark_known(&t))
        };
        let marked = noted(&done).into_iter().chain(noted(&declined)).max();
        if let Some(then) = marked {
            if !crate::shader_cache::preload_outgrown(then, now) {
                return;
            }
            self.preload_again = true;
            tracing::info!(mark = %done.display(), then, now, "settings menu: the title showed many pipelines since the last preload; asking again");
        } else {
            tracing::info!(mark = %done.display(), "settings menu: the shaders were not preloaded with these settings; asking");
        }
        self.asking_preload = true;
        crate::SETTINGS_MENU_OPEN.store(true, Ordering::Relaxed);
        self.changed = true;
    }

    /// Shows the recommended settings once on a PC, a few seconds after the
    /// first start with the launcher (before the preload's question: the
    /// translations depend on the settings), not on the warm-up start.
    fn maybe_ask_recommend(&mut self) {
        static BEGAN: OnceLock<std::time::Instant> = OnceLock::new();
        if self.recommend_asked {
            return;
        }
        if BEGAN.get_or_init(std::time::Instant::now).elapsed() < Duration::from_secs(3) {
            return;
        }
        self.recommend_asked = true;
        if get("SIXMOON_MENU_PLAY").is_empty() || get("SIXMOON_RECOMMEND_ASK") == "0" {
            return;
        }
        if recommended_mark().is_none_or(|m| m.exists()) {
            return;
        }
        self.show_recommend();
    }

    /// Opens the menu on the recommended settings.
    fn show_recommend(&mut self) {
        let pc = Pc::read();
        tracing::info!(?pc, recommended = ?recommend(&pc), "settings menu: recommended settings shown");
        self.pc = Some(pc);
        self.asking_recommend = true;
        crate::SETTINGS_MENU_OPEN.store(true, Ordering::Relaxed);
        self.changed = true;
    }

    /// The answer to the recommended settings: yes sets and saves them (and
    /// restarts when one applies only then), no keeps what there is.
    fn answer_recommend(&mut self, yes: bool) {
        self.asking_recommend = false;
        if let Some(mark) = recommended_mark() {
            if let Some(dir) = mark.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(&mark, "the recommended settings were offered on this PC\r\n");
        }
        let Some(pc) = self.pc.clone() else { return };
        if !yes {
            crate::SETTINGS_MENU_OPEN.store(false, Ordering::Relaxed);
            return;
        }
        for (var, value) in recommend(&pc) {
            if let Some(i) = ITEMS.iter().position(|item| item.var == var) {
                self.values[i] = value.to_owned();
            }
        }
        let needs_restart = ITEMS.iter().enumerate().any(|(i, item)| self.values[i] != self.at_start[i] && !live(item));
        if self.save() && needs_restart {
            self.restart(false);
        } else {
            crate::SETTINGS_MENU_OPEN.store(false, Ordering::Relaxed);
        }
    }

    /// The answer to the question at the start: yes preloads (the game
    /// restarts through the launcher), no is remembered.
    fn answer_preload(&mut self, yes: bool) {
        self.asking_preload = false;
        if yes {
            if self.save() {
                self.restart(true);
            }
            return;
        }
        if let Some((_, declined)) = crate::shader_cache::preload_marks() {
            if let Some(dir) = declined.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let said = crate::shader_cache::preload_mark_text("the player said no to the preload with these settings", known_pipelines_bytes());
            let _ = std::fs::write(&declined, said);
        }
        crate::SETTINGS_MENU_OPEN.store(false, Ordering::Relaxed);
    }

    /// A key pressed while the menu is shown.
    fn key(&mut self, vk: u16) {
        let rows = rows_of(self.tab);
        let total = rows.len().max(1);
        self.at = self.at.min(total - 1);
        match vk {
            VK_UP => self.at = step_rows(&rows, self.at, -1),
            VK_DOWN => self.at = step_rows(&rows, self.at, 1),
            VK_TAB | VK_NEXT => self.go_tab((self.tab + 1) % TABS),
            VK_PRIOR => self.go_tab((self.tab + TABS - 1) % TABS),
            VK_LEFT => self.act(rows[self.at], -1),
            VK_RIGHT | VK_RETURN => self.act(rows[self.at], 1),
            _ => {}
        }
    }

    fn go_tab(&mut self, tab: usize) {
        self.tab = tab;
        let rows = rows_of(tab);
        self.at = if rows.first().is_some_and(|r| r.pickable()) { 0 } else { step_rows(&rows, 0, 1) };
        self.note.clear();
    }

    /// A click on a part of the menu.
    fn click(&mut self, click: Click) {
        let rows = rows_of(self.tab);
        match click {
            Click::Tab(t) => self.go_tab(t),
            Click::Row(n) => {
                if let Some(row) = rows.get(n).copied().filter(|r| r.pickable()) {
                    self.at = n;
                    self.act(row, 1);
                }
            }
            Click::Less(n) | Click::More(n) => {
                if let Some(row) = rows.get(n).copied() {
                    self.at = n;
                    self.act(row, if matches!(click, Click::Less(_)) { -1 } else { 1 });
                }
            }
            Click::Save => self.save_and_ask(),
            Click::Yes => {
                self.asking = false;
                if self.save() {
                    self.restart(false);
                }
            }
            Click::No => self.asking = false,
        }
    }

    /// Binds `key` to `action`: at once (the environment, which the input
    /// module reads again) and in the settings file.
    fn bind(&mut self, action: usize, key: u8) {
        let var = format!("SIXMOON_KEY_{}", ACTIONS[action].0);
        // SAFETY: as `apply_live`: read by this process with std::env::var.
        unsafe { std::env::set_var(&var, key.to_string()) };
        crate::KEYMAP_CHANGES.fetch_add(1, Ordering::Relaxed);
        self.bindings.retain(|(k, _)| *k != var);
        self.bindings.push((var, key.to_string()));
        if self.save() {
            self.note = T.key_changed.get(lang()).to_owned();
        }
    }

    /// Saves, and asks whether to restart now when a change applies only then.
    fn save_and_ask(&mut self) {
        let needs_restart = ITEMS.iter().enumerate().any(|(i, item)| self.values[i] != self.at_start[i] && !live(item));
        if self.save() && needs_restart {
            self.asking = true;
        }
    }

    /// Enter, Left (-1) or Right (+1) on a row: a setting changes, an action runs.
    fn act(&mut self, row: Row, step: isize) {
        // Only an Enter right after the first one starts a preload.
        let confirmed = self.note == T.confirm_preload.get(lang());
        let quit_confirmed = self.note == T.confirm_quit.get(lang());
        let import_confirmed = self.note.starts_with(T.confirm_import.get(lang()));
        if confirmed || quit_confirmed || import_confirmed {
            self.note.clear();
        }
        match row {
            Row::Item(i) => self.change_and_save(i, step),
            Row::Key(section, k) if step > 0 => {
                if let Some(action) = CONTROLS[section].1[k].action {
                    self.capturing = Some(action);
                    self.note.clear();
                    CAPTURE.store(true, Ordering::Relaxed);
                }
            }
            Row::Action(a) if step > 0 => match a {
                0 => self.save_and_ask(),
                PRELOAD if !confirmed => self.note = T.confirm_preload.get(lang()).to_owned(),
                PRELOAD => {
                    if self.save() {
                        self.restart(true);
                    }
                }
                2 => self.show_recommend(),
                3 => self.reset(),
                EXPORT => {
                    self.note = match super::saves::export() {
                        Ok(to) => format!("{} {}", T.exported.get(lang()), to.display()),
                        Err(e) => format!("{} {e}", T.save_failed.get(lang())),
                    }
                }
                IMPORT => {
                    self.note = match super::saves::newest() {
                        None => T.no_import.get(lang()).to_owned(),
                        Some(from) if !import_confirmed => format!(
                            "{} {}",
                            T.confirm_import.get(lang()),
                            from.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
                        ),
                        Some(from) => match super::saves::queue_import(&from) {
                            Ok(()) => T.import_queued.get(lang()).to_owned(),
                            Err(e) => format!("{} {e}", T.save_failed.get(lang())),
                        },
                    }
                }
                QUIT if !quit_confirmed => self.note = T.confirm_quit.get(lang()).to_owned(),
                QUIT => self.quit(),
                _ => crate::SETTINGS_MENU_OPEN.store(false, Ordering::Relaxed),
            },
            _ => {}
        }
    }

    /// Paints the menu on `canvas` (the whole picture) and notes its clickable parts.
    fn paint(&mut self, canvas: &mut Canvas) {
        let lang = lang();
        let mut hits = Vec::new();
        let (w, h) = (canvas.w as i32, canvas.h as i32);
        let s = |v: f32| (v * h as f32 / 1080.0).round() as i32;
        canvas.clear();
        canvas.rect(0, 0, w, h, PANEL);
        canvas.rect(0, 0, w, s(130.0), PANEL_DARK);
        let heading = |size: f32, colour: Rgba, align: Align| Style { face: Face::Heading, size: s(size) as u32, colour, align, upper: true };
        let body = |size: f32, colour: Rgba| Style { face: Face::Body, size: s(size) as u32, colour, align: Align::Left, upper: false };
        let light = |size: f32, colour: Rgba| Style { face: Face::Light, size: s(size) as u32, colour, align: Align::Left, upper: false };
        let left = s(60.0);
        let over = |hit: &Hit| self.pointer.is_some_and(|p| hit.holds(p));
        // Title and tabs.
        canvas.text(T.title.get(lang), left, s(22.0), heading(40.0, WHITE, Align::Left));
        let mut x = left;
        let tab_y = s(78.0);
        let tab_h = s(46.0);
        for (t, name) in T.tabs.iter().enumerate() {
            let text = name.get(lang).to_uppercase();
            let (tw, _) = Canvas::measure(&text, heading(26.0, WHITE, Align::Left));
            let box_w = tw + s(44.0);
            let hit = Hit { x, y: tab_y, w: box_w, h: tab_h, click: Click::Tab(t) };
            let active = t == self.tab;
            let fill = if active { WHITE } else if over(&hit) { TAB_OVER } else { TAB_OFF };
            canvas.rect(x, tab_y, box_w, tab_h, fill);
            canvas.text(&text, x + s(22.0), tab_y + s(7.0), heading(26.0, if active { INK } else { WHITE }, Align::Left));
            hits.push(hit);
            x += box_w + s(8.0);
        }
        // Rows.
        let rows = rows_of(self.tab);
        let row_h = s(54.0);
        let list_w = (w as f32 * 0.58) as i32;
        let value_x = left + (list_w as f32 * 0.62) as i32;
        let mut y = s(160.0);
        let max_rows = ((h - s(160.0) - s(300.0)) / row_h).max(1) as usize;
        let first = self.at.saturating_sub(max_rows / 2).min(rows.len().saturating_sub(max_rows));
        for (n, row) in rows.iter().enumerate().skip(first).take(max_rows) {
            let picked = n == self.at;
            let hit = Hit { x: left - s(16.0), y, w: list_w, h: row_h, click: Click::Row(n) };
            if picked {
                canvas.fade_rect(left - s(16.0), y, list_w, row_h, BAR);
            } else if row.pickable() && over(&hit) {
                canvas.fade_rect(left - s(16.0), y, list_w, row_h, Rgba(255, 255, 255, 40));
            }
            let ink = if picked { INK } else { WHITE };
            match *row {
                Row::Item(i) => {
                    let item = &ITEMS[i];
                    canvas.text(item.label.get(lang), left, y + s(12.0), body(26.0, ink));
                    let value = shown_value(item, &self.values[i], lang);
                    canvas.text("‹", value_x, y + s(10.0), body(28.0, ink));
                    canvas.text(&value, value_x + s(26.0), y + s(12.0), body(26.0, ink));
                    let (vw, _) = Canvas::measure(&value, body(26.0, ink));
                    canvas.text("›", value_x + s(34.0) + vw, y + s(10.0), body(28.0, ink));
                    hits.push(Hit { x: value_x - s(10.0), y, w: s(30.0), h: row_h, click: Click::Less(n) });
                    hits.push(Hit { x: value_x + s(26.0) + vw, y, w: s(30.0), h: row_h, click: Click::More(n) });
                    let mut mark = String::new();
                    if self.values[i] != self.started[i] {
                        mark.push('*');
                    }
                    if live(item) {
                        if !mark.is_empty() {
                            mark.push(' ');
                        }
                        mark.push_str(T.live.get(lang));
                    }
                    if !mark.is_empty() {
                        canvas.text(&mark, left + list_w - s(36.0), y + s(16.0), Style { face: Face::Light, size: s(18.0) as u32, colour: PINK, align: Align::Right, upper: true });
                    }
                }
                Row::Action(a) => {
                    canvas.text(T.actions[a].get(lang), left, y + s(11.0), heading(26.0, ink, Align::Left));
                }
                Row::Head(section) => {
                    canvas.text(CONTROLS[section].0.get(lang), left, y + s(18.0), Style { face: Face::Heading, size: s(22.0) as u32, colour: PINK, align: Align::Left, upper: true });
                    canvas.hline(left, y + row_h - s(6.0), list_w - s(40.0), Rgba(255, 255, 255, 50));
                }
                Row::Key(section, k) => {
                    let key = &CONTROLS[section].1[k];
                    let capturing = key.action.is_some() && key.action == self.capturing;
                    let name = match key.action {
                        Some(_) if capturing => T.press_key.get(lang).to_owned(),
                        Some(action) => key_name(bound(action), lang),
                        None => key.key.to_owned(),
                    };
                    let cap = Style { face: Face::Heading, size: s(22.0) as u32, colour: INK, align: Align::Center, upper: true };
                    let kw = Canvas::measure(&name, cap).0 + s(24.0);
                    let fill = if capturing { PINK } else if picked { INK } else { KEYCAP };
                    canvas.rect(left, y + s(8.0), kw, s(38.0), fill);
                    canvas.text(&name, left + kw / 2, y + s(15.0), Style { colour: if picked || capturing { WHITE } else { INK }, ..cap });
                    canvas.text(key.what.get(lang), left + s(260.0).max(kw + s(20.0)), y + s(12.0), body(26.0, ink));
                }
            }
            hits.push(hit);
            y += row_h;
        }
        // More rows above or below the window shown.
        if first > 0 {
            canvas.text("▲", left + list_w - s(40.0), s(136.0), Style { face: Face::Heading, size: s(20.0) as u32, colour: DIM, align: Align::Right, upper: true });
        }
        if first + max_rows < rows.len() {
            canvas.text(&format!("▼ {}", T.more.get(lang)), left + list_w - s(40.0), y + s(2.0), Style { face: Face::Heading, size: s(20.0) as u32, colour: PINK, align: Align::Right, upper: true });
        }
        // The explanation of the row picked, wrapped.
        let about = match rows.get(self.at) {
            Some(Row::Item(i)) => ITEMS[*i].about.get(lang),
            Some(Row::Action(a)) => T.about_actions[*a].get(lang),
            Some(Row::Key(section, k)) => if CONTROLS[*section].1[*k].action.is_some() { T.about_bind.get(lang) } else { T.about_key.get(lang) },
            Some(Row::Head(_)) => T.about_head.get(lang),
            None => "",
        };
        let about_y = h - s(290.0);
        canvas.hline(left, about_y - s(12.0), list_w, Rgba(255, 255, 255, 60));
        let style = light(22.0, DIM);
        let mut yy = about_y;
        for line in Canvas::wrap(about, list_w - s(20.0), style) {
            canvas.text(&line, left, yy, style);
            yy += s(28.0);
        }
        // The note, the key prompts, the buttons and the credit.
        let note = if self.note.is_empty() { T.changed.get(lang).to_owned() } else { self.note.clone() };
        canvas.text(&note, left, h - s(150.0), light(20.0, if self.note.is_empty() { DIM } else { PINK }));
        let mut px = left;
        let py = h - s(92.0);
        for (what, key) in [(T.help_pick.get(lang), "▲▼"), (T.help_change.get(lang), "◄ ►"), (T.help_tab.get(lang), "TAB"), (T.help_back.get(lang), "ESC"), (T.help_click.get(lang), "🖱")] {
            let (tw, _) = canvas.text(what, px, py + s(6.0), heading(28.0, WHITE, Align::Left));
            px += tw + s(14.0);
            let kw = Canvas::measure(key, heading(22.0, INK, Align::Center)).0 + s(24.0);
            canvas.rect(px, py + s(2.0), kw, s(38.0), KEYCAP);
            canvas.text(key, px + kw / 2, py + s(9.0), Style { face: Face::Heading, size: s(22.0) as u32, colour: INK, align: Align::Center, upper: true });
            px += kw + s(40.0);
        }
        // The buttons, from the right.
        let mut bx = w - s(60.0);
        for (text, click) in [(T.save_button.get(lang), Click::Save)] {
            let style = heading(26.0, INK, Align::Center);
            let bw = Canvas::measure(text, style).0 + s(48.0);
            bx -= bw;
            let hit = Hit { x: bx, y: py - s(4.0), w: bw, h: s(50.0), click };
            canvas.rect(bx, py - s(4.0), bw, s(50.0), if over(&hit) { PINK } else { KEYCAP });
            canvas.text(text, bx + bw / 2, py + s(7.0), Style { colour: if over(&hit) { WHITE } else { INK }, ..style });
            hits.push(hit);
            bx -= s(16.0);
        }
        canvas.text(REPO, w - s(40.0), h - s(40.0), Style { face: Face::Light, size: s(17.0) as u32, colour: DIM, align: Align::Right, upper: false });
        // The recommended settings.
        if self.asking_recommend {
            let pc = self.pc.clone().unwrap_or_default();
            let rec = recommend(&pc);
            canvas.rect(0, 0, w, h, Rgba(10, 6, 16, 210));
            let box_w = s(1200.0);
            let low_ram = pc.ram_mb > 0 && pc.ram_mb < 31 * 1024;
            let box_h = s(if low_ram { 860.0 } else { 800.0 });
            let (bx, by) = ((w - box_w) / 2, (h - box_h) / 2);
            canvas.rect(bx, by, box_w, box_h, PANEL_DARK);
            canvas.rect(bx, by, box_w, s(6.0), PINK);
            canvas.text(T.rec_title.get(lang), bx + s(40.0), by + s(30.0), heading(36.0, WHITE, Align::Left));
            let mut yy = by + s(96.0);
            canvas.text(T.rec_found.get(lang), bx + s(40.0), yy, Style { face: Face::Heading, size: s(22.0) as u32, colour: PINK, align: Align::Left, upper: true });
            yy += s(36.0);
            let gb = |mb: u64| format!("{:.0} GB", mb as f64 / 1024.0);
            let found = [
                (T.rec_cpu.get(lang), if pc.threads > 0 { format!("{} ({} threads)", pc.cpu, pc.threads) } else { pc.cpu.clone() }),
                (T.rec_ram.get(lang), gb(pc.ram_mb)),
                (T.rec_gpu.get(lang), format!("{} ({})", pc.gpu, gb(pc.vram_mb))),
            ];
            for (what, value) in found {
                canvas.text(what, bx + s(40.0), yy, body(24.0, DIM));
                canvas.text(&value, bx + s(320.0), yy, body(24.0, WHITE));
                yy += s(34.0);
            }
            yy += s(16.0);
            canvas.text(T.rec_will.get(lang), bx + s(40.0), yy, Style { face: Face::Heading, size: s(22.0) as u32, colour: PINK, align: Align::Left, upper: true });
            yy += s(36.0);
            for (var, value) in &rec {
                let Some(i) = ITEMS.iter().position(|item| item.var == *var) else { continue };
                let item = &ITEMS[i];
                let changes = self.values[i] != *value;
                canvas.text(item.label.get(lang), bx + s(40.0), yy, body(24.0, DIM));
                let shown = shown_value(item, value, lang);
                canvas.text(&shown, bx + s(560.0), yy, body(24.0, if changes { WHITE } else { DIM }));
                if changes {
                    let now = shown_value(item, &self.values[i], lang);
                    canvas.text(&format!("({now})"), bx + box_w - s(40.0), yy + s(2.0), Style { face: Face::Light, size: s(20.0) as u32, colour: DIM, align: Align::Right, upper: false });
                }
                yy += s(32.0);
            }
            if low_ram {
                yy += s(10.0);
                let style = body(22.0, PINK);
                for line in Canvas::wrap(T.rec_low_ram.get(lang), box_w - s(80.0), style) {
                    canvas.text(&line, bx + s(40.0), yy, style);
                    yy += s(30.0);
                }
            }
            canvas.text(T.rec_apply.get(lang), bx + s(40.0), by + box_h - s(120.0), body(24.0, WHITE));
            let mut x = bx + box_w - s(40.0);
            hits.clear();
            for (text, click) in [(T.no.get(lang), Click::No), (T.yes.get(lang), Click::Yes)] {
                let cap = heading(26.0, INK, Align::Center);
                let bw = Canvas::measure(text, cap).0 + s(60.0);
                x -= bw;
                let hit = Hit { x, y: by + box_h - s(80.0), w: bw, h: s(50.0), click };
                let primary = click == Click::Yes;
                canvas.rect(hit.x, hit.y, bw, s(50.0), if over(&hit) { PINK } else if primary { KEYCAP } else { TAB_OVER });
                canvas.text(text, x + bw / 2, hit.y + s(11.0), Style { colour: if over(&hit) || !primary { WHITE } else { INK }, ..cap });
                hits.push(hit);
                x -= s(16.0);
            }
            canvas.text(&format!("ENTER = {}   ESC = {}", T.yes.get(lang), T.no.get(lang)), bx + s(40.0), by + box_h - s(66.0), light(20.0, DIM));
        }
        // The question at the start: preload the shaders?
        if self.asking_preload {
            canvas.rect(0, 0, w, h, Rgba(10, 6, 16, 200));
            let box_w = s(1100.0);
            let box_h = s(420.0);
            let (bx, by) = ((w - box_w) / 2, (h - box_h) / 2);
            canvas.rect(bx, by, box_w, box_h, PANEL_DARK);
            canvas.rect(bx, by, box_w, s(6.0), PINK);
            canvas.text(T.preload_title.get(lang), bx + s(40.0), by + s(30.0), heading(36.0, WHITE, Align::Left));
            let style = body(24.0, DIM);
            let mut yy = by + s(92.0);
            let ask = if self.preload_again { T.preload_again.get(lang) } else { T.preload_ask.get(lang) };
            for line in Canvas::wrap(ask, box_w - s(80.0), style) {
                canvas.text(&line, bx + s(40.0), yy, style);
                yy += s(32.0);
            }
            let mut x = bx + box_w - s(40.0);
            hits.clear();
            for (text, click) in [(T.no.get(lang), Click::No), (T.yes.get(lang), Click::Yes)] {
                let cap = heading(26.0, INK, Align::Center);
                let bw = Canvas::measure(text, cap).0 + s(60.0);
                x -= bw;
                let hit = Hit { x, y: by + box_h - s(80.0), w: bw, h: s(50.0), click };
                let primary = click == Click::Yes;
                canvas.rect(hit.x, hit.y, bw, s(50.0), if over(&hit) { PINK } else if primary { KEYCAP } else { TAB_OVER });
                canvas.text(text, x + bw / 2, hit.y + s(11.0), Style { colour: if over(&hit) || !primary { WHITE } else { INK }, ..cap });
                hits.push(hit);
                x -= s(16.0);
            }
            canvas.text(&format!("ENTER = {}   ESC = {}", T.yes.get(lang), T.no.get(lang)), bx + s(40.0), by + box_h - s(66.0), light(20.0, DIM));
        }
        // The question: restart now?
        if self.asking {
            canvas.rect(0, 0, w, h, Rgba(10, 6, 16, 150));
            let box_w = s(900.0);
            let box_h = s(260.0);
            let (bx, by) = ((w - box_w) / 2, (h - box_h) / 2);
            canvas.rect(bx, by, box_w, box_h, PANEL_DARK);
            canvas.rect(bx, by, box_w, s(6.0), PINK);
            let style = body(26.0, WHITE);
            let mut yy = by + s(40.0);
            for line in Canvas::wrap(T.restart_ask.get(lang), box_w - s(80.0), style) {
                canvas.text(&line, bx + s(40.0), yy, style);
                yy += s(34.0);
            }
            let mut x = bx + box_w - s(40.0);
            // Only these two take a click while the question is up.
            hits.clear();
            for (text, click) in [(T.no.get(lang), Click::No), (T.yes.get(lang), Click::Yes)] {
                let cap = heading(26.0, INK, Align::Center);
                let bw = Canvas::measure(text, cap).0 + s(60.0);
                x -= bw;
                let hit = Hit { x, y: by + box_h - s(80.0), w: bw, h: s(50.0), click };
                let primary = click == Click::Yes;
                canvas.rect(hit.x, hit.y, bw, s(50.0), if over(&hit) { PINK } else if primary { KEYCAP } else { TAB_OVER });
                canvas.text(text, x + bw / 2, hit.y + s(11.0), Style { colour: if over(&hit) || !primary { WHITE } else { INK }, ..cap });
                hits.push(hit);
                x -= s(16.0);
            }
            canvas.text(&format!("ENTER = {}   ESC = {}", T.yes.get(lang), T.no.get(lang)), bx + s(40.0), by + box_h - s(66.0), light(20.0, DIM));
        }
        // The pointer, when the system's is hidden.
        if let Some((px, py)) = self.pointer {
            if pointer_hidden() {
                canvas.cursor(px, py, (h / 720).max(1));
            }
        }
        self.hits = hits;
    }

    /// Records the draw of the menu (or the frame-rate line) over `back` (in
    /// the copy-destination state, left so).
    pub(super) fn draw(&mut self, host: &Host, list: &HostList, back: &ID3D12Resource, (width, height): (u32, u32), format: DXGI_FORMAT) {
        if self.failed || width == 0 || height == 0 {
            return;
        }
        let open = Self::open();
        let line = if open { None } else { fps_line() };
        // The menu draws its own pointer while shown (the system's is hidden with the mouse captured).
        // (No pointer outside the menu: with mouse look the cursor sits in the middle.)
        let cursor: Option<(i32, i32)> = None;
        // The start's notice, for its first seconds on the picture (not over the menu).
        let since = *self.notice_since.get_or_insert_with(std::time::Instant::now);
        let notice_on = !self.notice.is_empty() && !open && since.elapsed() < NOTICE_FOR;
        if !open && line.is_none() && cursor.is_none() && !notice_on {
            if self.notice_painted {
                // (Gone: the next paint is the menu's or the line's, which clears it.)
                self.notice_painted = false;
                self.changed = true;
            }
            return;
        }
        // Our own draws are not part of a recorded frame (the recorder is in diagnostics builds).
        #[cfg(feature = "diagnostics")]
        let _ours = crate::replay::record::unrecorded();
        if self.overlay.as_ref().is_none_or(|o| !o.fits(format, width, height)) {
            std::mem::forget(self.overlay.take());
            match Overlay::new(host, format, width, height) {
                Ok(o) => self.overlay = Some(o),
                Err(e) => {
                    tracing::warn!(error = %e, "the settings menu's overlay could not be made");
                    self.failed = true;
                    return;
                }
            }
            self.canvas = Some(Canvas::new(width, height));
            self.changed = true;
        }
        let line = match (&line, self.line_at) {
            (Some(_), Some(at)) if self.painted.is_some() && at.elapsed() < Duration::from_millis(500) => self.painted.clone(),
            _ => line,
        };
        if self.painted != line {
            self.painted = line.clone();
            self.line_at = line.as_ref().map(|_| std::time::Instant::now());
            self.changed = true;
        }
        if self.cursor_painted != cursor {
            self.cursor_painted = cursor;
            self.changed = true;
        }
        if self.notice_painted != notice_on {
            self.notice_painted = notice_on;
            self.changed = true;
        }
        if self.changed {
            self.changed = false;
            let Some(mut canvas) = self.canvas.take() else { return };
            if open {
                self.paint(&mut canvas);
            } else {
                canvas.clear();
                let s = |v: f32| (v * height as f32 / 1080.0).round() as i32;
                if let Some(l) = &line {
                    let style = Style { face: Face::Heading, size: s(24.0) as u32, colour: WHITE, align: Align::Left, upper: true };
                    let (tw, _) = Canvas::measure(l, style);
                    canvas.rect(s(10.0), s(10.0), tw + s(20.0), s(36.0), Rgba(20, 12, 30, 170));
                    canvas.text(l, s(20.0), s(15.0), style);
                }
                if let Some((px, py)) = cursor {
                    canvas.cursor(px, py, (height as i32 / 720).max(1));
                }
                if notice_on {
                    paint_notice(&mut canvas, &self.notice);
                }
            }
            if let Some(overlay) = &mut self.overlay {
                overlay.upload(list, &canvas);
            }
            self.canvas = Some(canvas);
        }
        if let Some(overlay) = &self.overlay {
            overlay.draw(host, list, back);
        }
    }
}

/// The start's notice as a card at the top of the picture, in the menu's style.
fn paint_notice(canvas: &mut Canvas, lines: &[String]) {
    let (w, h) = (canvas.w as i32, canvas.h as i32);
    let s = |v: f32| (v * h as f32 / 1080.0).round() as i32;
    let body = Style { face: Face::Body, size: s(22.0) as u32, colour: WHITE, align: Align::Left, upper: false };
    let head = Style { face: Face::Heading, size: s(20.0) as u32, colour: PINK, align: Align::Left, upper: true };
    let box_w = s(860.0).min(w - s(40.0));
    let wrapped: Vec<String> = lines.iter().flat_map(|l| Canvas::wrap(l, box_w - s(56.0), body)).collect();
    let line_h = s(30.0);
    let box_h = s(70.0) + line_h * wrapped.len() as i32 + s(14.0);
    let (x, y) = ((w - box_w) / 2, s(36.0));
    canvas.rect(x, y, box_w, box_h, PANEL_DARK);
    canvas.rect(x, y, box_w, s(5.0), PINK);
    canvas.text("SIXMOON", x + s(28.0), y + s(22.0), head);
    let mut yy = y + s(58.0);
    for line in &wrapped {
        canvas.text(line, x + s(28.0), yy, body);
        yy += line_h;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu() -> Menu {
        let values: Vec<String> = ITEMS.iter().map(|_| String::new()).collect();
        Menu { started: values.clone(), at_start: values.clone(), values, tab: 0, at: 0, note: String::new(), changed: false, painted: None, line_at: None, overlay: None, canvas: None, failed: false, hits: Vec::new(), pointer: None, cursor_painted: None, notice: Vec::new(), notice_since: None, notice_painted: false, asking: false, asking_preload: false, preload_again: false, preload_asked: false, asking_recommend: false, recommend_asked: false, pc: None, capturing: None, bindings: Vec::new() }
    }

    #[test]
    fn a_change_is_saved_at_once_however_the_game_was_started() {
        let home = std::env::temp_dir().join(format!("sixmoon-menu-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        // SAFETY: no other test in this crate reads these two.
        unsafe {
            std::env::remove_var("SIXMOON_MENU_FILE");
            std::env::set_var("SIXMOON_HOME", &home);
        }
        let mut menu = menu();
        let dlss = ITEMS.iter().position(|i| i.var == "SIXMOON_MENU_DLSS").expect("in the menu");
        menu.change_and_save(dlss, 1);
        let text = std::fs::read_to_string(home.join("sixmoon-settings.txt")).expect("saved without a save line");
        assert!(text.contains("SIXMOON_MENU_DLSS=quality"), "{text}");
        assert_eq!(menu.note, T.saved_when_exe.get(lang()));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn every_tab_has_rows_and_every_item_a_tab() {
        for tab in 0..TABS {
            assert!(!rows_of(tab).is_empty(), "tab {tab}");
        }
        for item in ITEMS {
            assert!(item.tab < TABS, "{}", item.var);
            assert!(!item.about.0.is_empty() && !item.about.1.is_empty() && !item.about.2.is_empty(), "{}", item.var);
        }
        assert_eq!(ITEMS.iter().filter(|i| i.var == MFG).count(), 1);
        assert_eq!(ITEMS.iter().filter(|i| i.var == LANG_VAR).count(), 1);
    }

    #[test]
    fn values_cycle_both_ways() {
        let mut menu = menu();
        menu.values = ITEMS.iter().map(|i| i.values[0].0.to_owned()).collect();
        menu.started = menu.values.clone();
        let n = ITEMS[0].values.len();
        for _ in 0..n {
            menu.change(0, 1);
        }
        assert_eq!(menu.values[0], ITEMS[0].values[0].0);
        menu.change(0, -1);
        assert_eq!(menu.values[0], ITEMS[0].values[n - 1].0);
    }

    #[test]
    fn the_recommendation_follows_the_pc() {
        let pc = |gpu: &str, vram_gb: u64, ram_gb: u64| Pc { cpu: "x".into(), threads: 16, ram_mb: ram_gb * 1024, gpu: gpu.into(), vram_mb: vram_gb * 1024 };
        let get = |r: &[(&str, &str)], var: &str| r.iter().find(|(v, _)| *v == var).map(|(_, x)| *x).unwrap_or("?").to_owned();
        let big = recommend(&pc("NVIDIA GeForce RTX 5090", 32, 64));
        assert_eq!((get(&big, "SIXMOON_MENU_CONSOLE"), get(&big, "SIXMOON_MENU_DLSS"), get(&big, "SIXMOON_MENU_FRAMEGEN"), get(&big, "SIXMOON_LEAN")), ("series-x".into(), "quality".into(), "4".into(), "".into()));
        let friend = recommend(&pc("NVIDIA GeForce RTX 5060 Ti", 16, 16));
        assert_eq!((get(&friend, "SIXMOON_MENU_CONSOLE"), get(&friend, "SIXMOON_MENU_DLSS"), get(&friend, "SIXMOON_MENU_FRAMEGEN"), get(&friend, "SIXMOON_LEAN")), ("series-s".into(), "performance".into(), "4".into(), "1".into()));
        let ti = recommend(&pc("NVIDIA GeForce RTX 4070 Ti", 12, 32));
        assert_eq!((get(&ti, "SIXMOON_MENU_CONSOLE"), get(&ti, "SIXMOON_LEAN")), ("series-x".into(), "1".into()));
        let old = recommend(&pc("NVIDIA GeForce RTX 3070", 8, 32));
        assert_eq!((get(&old, "SIXMOON_MENU_DLSS"), get(&old, "SIXMOON_MENU_FRAMEGEN")), ("balanced".into(), "0".into()));
        let amd = recommend(&pc("AMD Radeon RX 7900 XTX", 24, 64));
        assert_eq!(get(&amd, "SIXMOON_MENU_DLSS"), "off");
        // Every value is one the menu has.
        for r in [big, friend, old, amd] {
            for (var, value) in r {
                let item = ITEMS.iter().find(|i| i.var == var).unwrap_or_else(|| panic!("{var} in the menu"));
                assert!(index_of(item, value).is_some(), "{var}={value}");
            }
        }
        assert_eq!(rtx_model("NVIDIA GeForce RTX 4070 SUPER"), Some(4070));
    }

    #[test]
    fn locales_map_to_languages() {
        assert_eq!(lang_of_locale("pt-BR"), Lang::Pt);
        assert_eq!(lang_of_locale("es-MX"), Lang::Es);
        assert_eq!(lang_of_locale("en-GB"), Lang::En);
        assert_eq!(lang_of_locale(""), Lang::En);
    }

    #[test]
    fn the_menu_paints_in_every_language() {
        let mut canvas = Canvas::new(640, 360);
        let mut menu = menu();
        menu.paint(&mut canvas);
    }

    #[test]
    fn clicks_land_on_tabs_rows_arrows_and_buttons() {
        let mut canvas = Canvas::new(1920, 1080);
        let mut menu = menu();
        menu.values = ITEMS.iter().map(|i| i.values[0].0.to_owned()).collect();
        menu.started = menu.values.clone();
        menu.at_start = menu.values.clone();
        menu.paint(&mut canvas);
        let at = |click: Click| {
            let h = menu.hits.iter().find(|h| h.click == click).expect("painted");
            (h.x + h.w / 2, h.y + h.h / 2)
        };
        // The second tab's middle: its tab.
        let p = at(Click::Tab(CONTROLS_TAB));
        let click = menu.hits.iter().find(|h| h.holds(p)).map(|h| h.click);
        assert_eq!(click, Some(Click::Tab(CONTROLS_TAB)));
        menu.click(Click::Tab(CONTROLS_TAB));
        assert_eq!(menu.tab, CONTROLS_TAB);
        assert!(rows_of(CONTROLS_TAB)[menu.at].pickable());
        menu.paint(&mut canvas);
        // Enter on a bindable key row starts a capture; a captured key binds and is saved.
        let rows = rows_of(CONTROLS_TAB);
        let first_bind = rows.iter().position(|r| matches!(r, Row::Key(sec, k) if CONTROLS[*sec].1[*k].action.is_some())).expect("a bindable row");
        menu.at = first_bind;
        menu.act(rows[first_bind], 1);
        assert!(menu.capturing.is_some() && CAPTURE.load(Ordering::Relaxed));
        CAPTURE.store(false, Ordering::Relaxed);
        let action = menu.capturing.take().expect("capturing");
        menu.bind(action, b'M');
        assert_eq!(bound(action), b'M');
        assert!(menu.bindings.iter().any(|(k, v)| k == &format!("SIXMOON_KEY_{}", ACTIONS[action].0) && v == "77"));
        assert_eq!(key_name(1, Lang::En), "LEFT BUTTON");
        assert!(!key_name(b'M', Lang::En).is_empty());
        // SAFETY: test only; undone for the other tests.
        unsafe { std::env::remove_var(format!("SIXMOON_KEY_{}", ACTIONS[action].0)) };
        // The arrows of the first row change its value both ways.
        let before = menu.values.clone();
        let i = match rows_of(CONTROLS_TAB)[0] {
            Row::Item(i) => i,
            other => panic!("{other:?}"),
        };
        menu.click(Click::More(0));
        assert_eq!(menu.values[i], ITEMS[i].values[1].0);
        menu.click(Click::Less(0));
        assert_eq!(menu.values, before);
        // Heads are skipped by the keys.
        let rows = rows_of(CONTROLS_TAB);
        let head = rows.iter().position(|r| matches!(r, Row::Head(_))).expect("a head");
        assert!(rows[step_rows(&rows, head - 1, 1)].pickable());
        assert!(menu.hits.iter().any(|h| h.click == Click::Save));
        // A save after a change that needs a restart asks; No keeps the menu, Yes would restart.
        let home = std::env::temp_dir().join(format!("sixmoon-menu-ask-{}", std::process::id()));
        // SAFETY: no other test in this crate reads these two at the same time as the save test (serial by name).
        unsafe {
            std::env::remove_var("SIXMOON_MENU_FILE");
            std::env::set_var("SIXMOON_HOME", &home);
        }
        menu.click(Click::Save);
        assert!(!menu.asking, "nothing changed");
        menu.click(Click::More(0));
        menu.click(Click::Save);
        assert!(menu.asking, "a change that applies at the next start");
        menu.paint(&mut canvas);
        assert!(menu.hits.iter().all(|h| matches!(h.click, Click::Yes | Click::No)));
        menu.click(Click::No);
        assert!(!menu.asking);
        let _ = std::fs::remove_dir_all(&home);
    }

    /// `SIXMOON_MENU_SNAPSHOT=<folder>`: the menu at 1920x1080, every tab, as raw RGBA
    /// files in that folder (to look at the layout without the game).
    #[test]
    fn snapshot_when_asked() {
        let Some(folder) = std::env::var_os("SIXMOON_MENU_SNAPSHOT") else { return };
        let folder = std::path::PathBuf::from(folder);
        let mut canvas = Canvas::new(1920, 1080);
        let mut menu = menu();
        menu.values = ITEMS.iter().map(|i| i.values[0].0.to_owned()).collect();
        if let Some(i) = ITEMS.iter().position(|i| i.var == LANG_VAR) {
            menu.values[i] = "ja-JP".to_owned();
        }
        menu.started = menu.values.clone();
        for tab in 0..TABS {
            menu.go_tab(tab);
            menu.at = step_rows(&rows_of(tab), menu.at, 1);
            // The pointer over the second tab's box, and the cursor drawn.
            menu.pointer = Some((260, 100));
            menu.paint(&mut canvas);
            std::fs::write(folder.join(format!("tab{tab}.rgba")), canvas.pixels()).expect("written");
        }
        menu.go_tab(0);
        menu.asking = true;
        menu.pointer = Some((1180, 640));
        menu.paint(&mut canvas);
        std::fs::write(folder.join("ask.rgba"), canvas.pixels()).expect("written");
        menu.asking = false;
        menu.asking_preload = true;
        menu.paint(&mut canvas);
        std::fs::write(folder.join("preload.rgba"), canvas.pixels()).expect("written");
        menu.asking_preload = false;
        menu.asking_recommend = true;
        menu.pc = Some(Pc { cpu: "AMD Ryzen 7 9800X3D 8-Core Processor".into(), threads: 16, ram_mb: 16 * 1024, gpu: "NVIDIA GeForce RTX 5060 Ti".into(), vram_mb: 16 * 1024 });
        menu.paint(&mut canvas);
        std::fs::write(folder.join("recommend.rgba"), canvas.pixels()).expect("written");
        canvas.clear();
        paint_notice(&mut canvas, &[
            notice_line("GPU: NVIDIA GEFORCE RTX 5060 TI", lang()),
            notice_line("FRAME GEN: DLSS, SUPPORTED HERE (F1 MENU: 2X-6X)", lang()),
            L3("Primeira vez desta versão: 30 segundos depois de entrar no jogo, ele reinicia sozinho uma vez (um aquecimento que tira os engasgos).", "", "").get(Lang::Pt).to_owned(),
        ]);
        std::fs::write(folder.join("notice.rgba"), canvas.pixels()).expect("written");
    }
}
