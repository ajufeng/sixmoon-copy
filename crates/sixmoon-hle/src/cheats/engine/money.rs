//! Money: "Add money" through the title's own inventory reward, and "Set cash" past the carried-cash
//! limit by writing the cash item's amount. Both can harm a save, and both keep every check GHST
//! Trainer has (yrndeen/ghst-trainer `game_actions/risky.rs` and `risky/wallet.rs`, GPL-3.0-or-later;
//! the way and the offsets are oakboat's player-progress tool (`player_progress.cpp`) and KillianG's
//! mod SDK (`wallet.cpp`), MIT).
//!
//! The money functions are called at fixed offsets of one build, so **Add money** is refused unless:
//! - the executable's build stamp is the one the data file gives for them;
//! - each of the inventory, balance and grant offsets starts a function ([`image::function_start`]:
//!   an unwind entry starts there, or a leaf function does);
//! - the reward request's table lies in a data section and the "invalid transaction" value in a
//!   readable one;
//! - the player is there (`GET_PLAYER_PED`).
//!
//! Money is added in batches of at most $100,000, each read back from the balance before the next,
//! and given up after 5 s without the balance moving, or at the $20,000 the player can carry. GHST
//! wraps nothing in SEH (Rust cannot), so these checks are what stands between a wrong offset and a
//! crash.
//!
//! **Set cash** adds, on top: every function it calls must begin with KillianG's bytes (the data
//! file's `wallet_fn.*`); the player must be one of the story's two protagonists; and three readings
//! of the cash (the item's amount, the balance getter, the cash getter) must agree before it writes,
//! once, at most $2,000,000, then reads it back 5 s later to say whether the game kept it.
//!
//! Every read of the title's objects goes through `ReadProcessMemory` ([`mem`]).

use std::time::{Duration, Instant};

use super::data::{Data, layout};
use super::image::{self, Image};
use super::{Engine, Natives, Work, call, mem, nat};

/// One batch at most (oakboat's), how long its balance may take, and the most cash the player
/// can carry (the observed limit; not raised by Add money).
const BATCH: i64 = 100_000;
const WAIT: Duration = Duration::from_secs(5);
pub(super) const CASH_CAP: i64 = 20_000;
/// The most Set cash sets, and how long after it the amount is read again.
pub(super) const MAX_CASH: i64 = 2_000_000;
const RECHECK: Duration = Duration::from_secs(5);

layout!(
    /// Add money's offsets, hashes and the reward request's layout.
    Money = "money" {
        build: u32, inventory: u32, balance: u32, grant: u32, request_vtable: u32, invalid_transaction: u32,
        cash_item: u32, cash_currency: u32, request_type: u32, request_reason: u32, cash_reward: u32, grant_mode: u8,
        request_size: usize, request_vtable_at: usize, request_kind_at: usize, request_reason_at: usize,
        request_capacity_at: usize, request_count_at: usize, request_rewards_at: usize,
        reward_size: usize, reward_hash_at: usize, reward_amount_at: usize,
    }
);

layout!(
    /// Set cash's object layouts: the cash item, an inventory owner, a container, the game's callback.
    WalletLayout = "wallet" {
        item_quantity: usize, item_definition: usize, definition_hash: usize, owner_id: usize, owner_storage: usize,
        element_list: usize, element_count: usize, callback_invoke: usize, callback_copy: usize,
        callback_destroy: usize, callback_size: usize,
    }
);

/// Set cash's functions, by the names the data file gives them (`wallet_fn.<name>`).
const WALLET_FNS: [&str; 11] = [
    "hud_update",
    "bank",
    "stash",
    "cash",
    "total",
    "inventory_ready",
    "currency_definition",
    "for_each",
    "item_lookup",
    "callback_copy",
    "callback_destroy",
];

/// Set cash's checked functions (offsets in the image, in [`WALLET_FNS`]'s order), layout and the
/// player models it allows.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Wallet {
    l: WalletLayout,
    fns: [u32; 11],
    players: Vec<u64>,
}

impl Wallet {
    fn f(&self, name: &str) -> u32 {
        WALLET_FNS.iter().position(|n| *n == name).map_or(0, |i| self.fns[i])
    }
}

/// Add money's checks (see the module's list), each logged.
pub(super) fn gate(d: &Data, image: &Image) -> Result<Money, String> {
    let m = Money::load(d)?;
    if image.headers.timestamp != m.build {
        return Err(format!("this executable's build stamp is {:#010x}, not the one the money functions are for", image.headers.timestamp));
    }
    let read = |rva: u32, len: usize| mem::read_vec(image.base + rva as usize, len);
    for (name, rva) in [("inventory", m.inventory), ("balance", m.balance), ("grant", m.grant)] {
        match image::function_start(rva, &image.functions, &image.headers.sections, &read) {
            Ok(how) => tracing::info!(name, how, "cheats engine: money gate: a function's start"),
            Err(why) => return Err(format!("the {name} function is not at a function's start: {why}")),
        }
    }
    let section = |rva: u32| image.headers.sections.iter().find(|s| s.holds(rva));
    if !section(m.request_vtable).is_some_and(|s| !s.code()) {
        return Err("the reward request's table is not in a data section".into());
    }
    if !section(m.invalid_transaction).is_some_and(|s| s.readable()) {
        return Err("the invalid-transaction value is not in a readable section".into());
    }
    if m.request_size > 0x100 || m.reward_size > 0x40 {
        return Err("the reward request is larger than the trainer makes room for".into());
    }
    Ok(m)
}

/// Set cash's checks: Add money's passed, every function begins with its bytes, the layout reads.
pub(super) fn wallet_gate(d: &Data, image: &Image, money: &Result<Money, String>) -> Result<Wallet, String> {
    if let Err(why) = money {
        return Err(format!("the Add money checks did not pass ({why})"));
    }
    let l = WalletLayout::load(d)?;
    if l.callback_size > 0x100 || l.callback_invoke.max(l.callback_copy).max(l.callback_destroy) + 8 > l.callback_size {
        return Err("wallet.callback_* in the trainer's data file do not hold together".into());
    }
    let mut fns = [0u32; 11];
    for (i, name) in WALLET_FNS.iter().enumerate() {
        let key = format!("wallet_fn.{name}");
        let f = d.fields(&key)?;
        let (Some(rva), Some(want)) = (f.first().and_then(|t| super::data::int(t)).and_then(|v| u32::try_from(v).ok()), f.get(1).and_then(|t| super::data::bytes(t))) else {
            return Err(format!("{key} in the trainer's data file does not read"));
        };
        if mem::read_vec(image.base + rva as usize, want.len()).as_deref() != Some(&want[..]) {
            return Err(format!("the {name} function does not begin with its signature"));
        }
        fns[i] = rva;
    }
    let players = d.words("wallet.players").iter().filter_map(|w| super::data::int(w)).collect::<Vec<u64>>();
    if players.is_empty() {
        return Err("the trainer's data file has no wallet.players".into());
    }
    tracing::info!("cheats engine: set cash gate: every signature matches");
    Ok(Wallet { l, fns, players })
}

/// How much of `asked` fits under [`CASH_CAP`] with `balance` carried: `Err` with the balance when
/// none does.
pub(super) fn top_up(balance: i64, asked: i64) -> Result<i64, i64> {
    let room = CASH_CAP.saturating_sub(balance);
    if room <= 0 { Err(balance) } else { Ok(asked.max(0).min(room)) }
}

/// The amount Set cash writes: `before` plus `asked`, at most [`MAX_CASH`]; `None` when that is no
/// more.
pub(super) fn new_amount(before: i64, asked: i64) -> Option<i64> {
    let after = before.saturating_add(asked.max(0)).min(MAX_CASH);
    (after > before).then_some(after)
}

/// A believable balance (KillianG's bound).
fn believable(v: i64) -> bool {
    (0..=1_000_000_000_000).contains(&v)
}

/// The three readings of the cash, which must agree before a write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Readings {
    /// The cash item's amount.
    item: i64,
    /// The balance getter's, what Add money reads.
    balance: Option<i64>,
    /// The cash getter's.
    cash: Option<i64>,
}

impl Readings {
    fn agree(&self) -> bool {
        self.balance == Some(self.item) && self.cash == Some(self.item)
    }

    fn describe(&self) -> String {
        let show = |v: Option<i64>| v.map_or_else(|| "unreadable".to_owned(), |v| format!("${v}"));
        format!("item amount ${}, balance getter {}, cash getter {}", self.item, show(self.balance), show(self.cash))
    }
}

/// Add money under way: whose, how much is left, what the balance should become, since when.
pub(super) struct Cash {
    ped: [u64; 2],
    owner: usize,
    remaining: i64,
    expected: i64,
    at: Instant,
    total: i64,
}

/// Set cash waiting to read its amount back.
pub(super) struct Recheck {
    owner: usize,
    wrote: i64,
    before: i64,
    at: Instant,
}

#[repr(C, align(16))]
struct Room([u8; 0x100]);

impl Room {
    fn put(&mut self, at: usize, bytes: &[u8]) -> Result<(), String> {
        self.0.get_mut(at..at + bytes.len()).ok_or("a field lies past the room for it")?.copy_from_slice(bytes);
        Ok(())
    }
}

/// What the game's for-each hands [`collect`]: how to find the cash item in a container, and where
/// the items found go.
struct Scan {
    lookup: usize,
    list_at: usize,
    count_at: usize,
    cash_item: u32,
    items: [usize; 8],
    count: usize,
}

/// Called by the game's for-each for each container: the cash item in it, if any (KillianG's
/// `wallet.cpp`).
unsafe extern "system" fn collect(payload: *mut usize, element: usize, variant: u32) -> u32 {
    // SAFETY: the payload's first word is the `Scan` `cash_items` put there, alive (and not otherwise
    // borrowed) for the for-each call that calls this.
    let scan = unsafe { &mut *((*payload) as *mut Scan) };
    let list = mem::read_ptr(element + scan.list_at).unwrap_or(0);
    let mut count = [0u8; 2];
    if list == 0 || !mem::read(element + scan.count_at, &mut count) {
        return 1;
    }
    // SAFETY: the game's item lookup, its signature checked, with the list and count the game gave
    // this container, as its balance getter passes them.
    let item = unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize, u16, u32, u32) -> usize>(scan.lookup)(list, u16::from_le_bytes(count), scan.cash_item, variant) };
    if item != 0 && scan.count < scan.items.len() {
        scan.items[scan.count] = item;
        scan.count += 1;
    }
    1
}

impl Engine {
    fn rva(&self, rva: u32) -> usize {
        self.base + rva as usize
    }

    /// Why Set cash cannot be done in this run, if so.
    pub fn cash_missing(&self) -> Option<String> {
        self.missing(Work::Money).or_else(|| self.wallet.as_ref().err().map(|why| format!("Set cash is off: {why}.")))
    }

    /// The player's inventory owner (oakboat's getter; Add money's gate passed).
    ///
    /// # Safety
    /// On the title's update thread.
    unsafe fn inventory_owner(&self, m: &Money) -> usize {
        // SAFETY: the function oakboat's tool calls at this offset of the build the gate checked; it takes nothing.
        unsafe { std::mem::transmute::<usize, unsafe extern "system" fn() -> usize>(self.rva(m.inventory))() }
    }

    /// The cash balance of `owner`.
    ///
    /// # Safety
    /// As [`Engine::inventory_owner`]; `owner` is what it gave.
    unsafe fn balance(&self, m: &Money, owner: usize) -> Option<i64> {
        // SAFETY: as above, with oakboat's arguments: (owner, item, currency).
        let b = unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize, u32, u32) -> i64>(self.rva(m.balance))(owner, m.cash_item, m.cash_currency) };
        (b >= 0).then_some(b)
    }

    /// One reward of `amount` granted to `owner`; its transaction.
    ///
    /// # Safety
    /// As [`Engine::balance`].
    unsafe fn grant(&self, m: &Money, owner: usize, amount: i64) -> Result<u32, String> {
        let mut reward = Room([0; 0x100]);
        reward.put(m.reward_hash_at, &m.cash_reward.to_le_bytes())?;
        reward.put(m.reward_amount_at, &(amount as f32).to_le_bytes())?;
        let mut request = Room([0; 0x100]);
        request.put(m.request_vtable_at, &(self.rva(m.request_vtable) as u64).to_le_bytes())?;
        request.put(m.request_kind_at, &m.request_type.to_le_bytes())?;
        request.put(m.request_reason_at, &m.request_reason.to_le_bytes())?;
        request.put(m.request_capacity_at, &1u32.to_le_bytes())?;
        request.put(m.request_count_at, &1u32.to_le_bytes())?;
        request.put(m.request_rewards_at, &(reward.0.as_ptr() as u64).to_le_bytes())?;
        let mut transaction = 0u32;
        // SAFETY: oakboat's call of the grant at the checked offset: (owner, transaction out,
        // request, mode); the worker copies the request (and its one reward) before it returns.
        unsafe {
            std::mem::transmute::<usize, unsafe extern "system" fn(usize, *mut u32, *const u8, u8)>(self.rva(m.grant))(owner, &mut transaction, request.0.as_ptr(), m.grant_mode)
        };
        let invalid = mem::read_u32(self.rva(m.invalid_transaction)).ok_or("the invalid-transaction value does not read")?;
        if transaction == invalid {
            return Err(format!("the game refused the reward (transaction {transaction:#x})"));
        }
        Ok(transaction)
    }

    /// The player as oakboat's tool names them (`GET_PLAYER_PED(0)`).
    ///
    /// # Safety
    /// On the title's update thread.
    unsafe fn player(&self, n: &dyn Natives) -> Result<[u64; 2], String> {
        // SAFETY: forwarded; GET_PLAYER_PED takes the player's index.
        let r = unsafe { call(n, nat::GET_PLAYER_PED, &[0]) }?;
        if r[0] == 0 { Err("there is no player".into()) } else { Ok([r[0], r[1]]) }
    }

    /// One batch of `cash`.
    ///
    /// # Safety
    /// As [`Engine::balance`].
    unsafe fn submit(&self, m: &Money, cash: &mut Cash) -> Result<(), String> {
        // SAFETY: forwarded.
        let before = unsafe { self.balance(m, cash.owner) }.ok_or("the balance does not read")?;
        let amount = cash.remaining.min(BATCH);
        let expected = before.checked_add(amount).ok_or("the balance would overflow")?.min(CASH_CAP.max(before));
        // SAFETY: forwarded.
        let transaction = unsafe { self.grant(m, cash.owner, amount) }?;
        cash.remaining -= amount;
        cash.expected = expected;
        cash.at = Instant::now();
        tracing::info!(amount, transaction = format_args!("{transaction:#x}"), before, expected, left = cash.remaining, "cheats engine: money: a batch sent");
        Ok(())
    }

    /// Add money: the first batch; [`Engine::keep_money`] the rest.
    ///
    /// # Safety
    /// On the title's update thread.
    pub(super) unsafe fn add(&self, n: &dyn Natives, amount: i64) -> Result<String, String> {
        if let Some(why) = self.missing(Work::Money) {
            return Err(why);
        }
        let m = self.money.clone()?;
        {
            let state = self.state();
            if state.cash.is_some() || state.recheck.is_some() {
                return Err("Money is still being added; wait for it to finish.".into());
            }
        }
        // SAFETY: forwarded; the gate passed.
        let cash = unsafe { self.start_add(n, &m, amount) }.map_err(|why| format!("Money not added: {why}."))?;
        let total = cash.total;
        self.state().cash = Some(cash);
        Ok(if amount > total { format!("Adding ${total} (up to the ${CASH_CAP} you can carry).") } else { format!("Adding ${total}.") })
    }

    /// Add money's first batch, after its checks.
    ///
    /// # Safety
    /// On the title's update thread; Add money's gate passed.
    unsafe fn start_add(&self, n: &dyn Natives, m: &Money, amount: i64) -> Result<Cash, String> {
        // SAFETY: forwarded.
        let ped = unsafe { self.player(n) }?;
        // SAFETY: forwarded.
        let owner = unsafe { self.inventory_owner(m) };
        if owner < 0x10000 {
            return Err("the player's inventory was not given".to_owned());
        }
        // SAFETY: forwarded; `owner` is what the getter gave.
        let balance = unsafe { self.balance(m, owner) }.ok_or("the balance does not read")?;
        let total = top_up(balance, amount).map_err(|b| format!("you already carry ${b}, the ${CASH_CAP} the game lets you carry; spend some first"))?;
        if total == 0 {
            return Err("no amount was asked for".to_owned());
        }
        let mut cash = Cash { ped, owner, remaining: total, expected: 0, at: Instant::now(), total };
        tracing::info!(asked = amount, balance, adding = total, "cheats engine: money: adding");
        // SAFETY: forwarded.
        unsafe { self.submit(m, &mut cash) }?;
        Ok(cash)
    }

    /// Each update while money is being added: the balance read back, the next batch, or the end.
    ///
    /// # Safety
    /// On the title's update thread.
    unsafe fn keep_add(&self, n: &dyn Natives, m: &Money, lines: &mut Vec<String>) {
        let mut slot = self.state().cash.take();
        let Some(cash) = slot.as_mut() else { return };
        // SAFETY: forwarded; the gate passed when it started.
        let same = unsafe { self.player(n) }.is_ok_and(|p| p == cash.ped) && unsafe { self.inventory_owner(m) } == cash.owner;
        // SAFETY: as above.
        let balance = if same { unsafe { self.balance(m, cash.owner) } } else { None };
        let end = match balance {
            _ if !same => Some(format!("Money: stopped, the player changed; ${} of ${} not added.", cash.remaining, cash.total)),
            None => Some("Money: stopped, the balance does not read.".to_owned()),
            Some(b) if b == cash.expected && b >= CASH_CAP && cash.remaining > 0 => {
                Some(format!("Money: stopped at the ${CASH_CAP} you can carry; balance ${b}, ${} not added.", cash.remaining))
            }
            Some(b) if b == cash.expected && cash.remaining == 0 => Some(format!("Money: ${} added; balance ${b}.", cash.total)),
            // SAFETY: forwarded.
            Some(b) if b == cash.expected => unsafe { self.submit(m, cash) }.err().map(|why| format!("Money: stopped, {why}; ${} not added.", cash.remaining)),
            Some(b) if b >= CASH_CAP => Some(format!("Money: stopped, the balance is ${b}, at the ${CASH_CAP} you can carry.")),
            Some(b) if cash.at.elapsed() > WAIT => Some(format!("Money: not confirmed; the balance is ${b}, ${} was expected. Stopped.", cash.expected)),
            Some(_) => None,
        };
        match end {
            Some(line) => {
                tracing::info!(%line, "cheats engine: money");
                lines.push(line);
            }
            None => self.state().cash = slot,
        }
    }

    /// The cash items of `owner`, found as the game's balance getter finds them.
    ///
    /// # Safety
    /// On the title's update thread; both gates passed; `owner` is what the inventory getter gave.
    unsafe fn cash_items(&self, m: &Money, w: &Wallet, owner: usize) -> Result<Vec<usize>, String> {
        let id = mem::read_u32(owner + w.l.owner_id).ok_or("the inventory's id does not read")?;
        let storage = mem::read_u64(owner + w.l.owner_storage).ok_or("the inventory's storage does not read")?;
        // SAFETY: the game's readiness check, its signature checked, as its balance getter calls it.
        if unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(u32, u64) -> u32>(self.rva(w.f("inventory_ready")))(id, storage) } == 0 {
            return Err("the inventory is not ready".into());
        }
        // SAFETY: the game's currency definition by hash, its signature checked.
        let currency = unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(u32) -> usize>(self.rva(w.f("currency_definition")))(m.cash_currency) };
        if currency == 0 {
            return Err("the cash currency is not known yet".into());
        }
        let mut scan = Scan { lookup: self.rva(w.f("item_lookup")), list_at: w.l.element_list, count_at: w.l.element_count, cash_item: m.cash_item, items: [0; 8], count: 0 };
        let mut callback = Room([0; 0x100]);
        callback.put(0, &(&raw mut scan as usize as u64).to_le_bytes())?;
        callback.put(w.l.callback_invoke, &(collect as *const () as usize as u64).to_le_bytes())?;
        callback.put(w.l.callback_copy, &(self.rva(w.f("callback_copy")) as u64).to_le_bytes())?;
        callback.put(w.l.callback_destroy, &(self.rva(w.f("callback_destroy")) as u64).to_le_bytes())?;
        // SAFETY: the game's for-each over the owner's containers of a currency, its signature
        // checked, as KillianG calls it; `scan` and `callback` outlive the call.
        unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize, usize, *mut u8)>(self.rva(w.f("for_each")))(owner, currency, callback.0.as_mut_ptr()) };
        Ok(scan.items[..scan.count].to_vec())
    }

    /// One of the four balance getters (bank, stash, cash, total), each taking nothing.
    fn getter(&self, w: &Wallet, name: &str) -> i64 {
        // SAFETY: a getter whose signature was checked; on the title's thread (every caller's).
        unsafe { std::mem::transmute::<usize, unsafe extern "system" fn() -> i64>(self.rva(w.f(name)))() }
    }

    /// The one cash item of `owner` and the three readings.
    ///
    /// # Safety
    /// As [`Engine::cash_items`].
    unsafe fn cash_item(&self, m: &Money, w: &Wallet, owner: usize) -> Result<(usize, Readings), String> {
        // SAFETY: forwarded.
        let items = unsafe { self.cash_items(m, w, owner) }?;
        let [item] = items[..] else { return Err(format!("{} cash items were found, not one", items.len())) };
        let definition = mem::read_ptr(item + w.l.item_definition).unwrap_or(0);
        if definition == 0 || mem::read_u32(definition + w.l.definition_hash) != Some(m.cash_item) {
            return Err("the item found is not cash".into());
        }
        let amount = mem::read_u64(item + w.l.item_quantity).map(|v| v as i64).filter(|v| believable(*v)).ok_or("the cash item's amount does not read")?;
        // SAFETY: forwarded.
        let balance = unsafe { self.balance(m, owner) };
        Ok((item, Readings { item: amount, balance, cash: Some(self.getter(w, "cash")).filter(|v| believable(*v)) }))
    }

    /// Set cash: the cash item's amount written once, then read back after [`RECHECK`].
    ///
    /// # Safety
    /// On the title's update thread.
    pub(super) unsafe fn cash(&self, n: &dyn Natives, amount: i64) -> Result<String, String> {
        if let Some(why) = self.cash_missing() {
            return Err(why);
        }
        let (m, w) = (self.money.clone()?, self.wallet.clone()?);
        {
            let state = self.state();
            if state.cash.is_some() || state.recheck.is_some() {
                return Err("Money is still being added; wait for it to finish.".into());
            }
        }
        // SAFETY: forwarded; both gates passed.
        let (owner, before, wrote) = unsafe { self.write_cash(n, &m, &w, amount) }.map_err(|why| format!("Cash not set: {why}."))?;
        self.state().recheck = Some(Recheck { owner, wrote, before, at: Instant::now() });
        Ok(format!("Set cash: ${before} -> ${wrote}; checking in {} s whether the game keeps it (back up your save first).", RECHECK.as_secs()))
    }

    /// Set cash's checks and its one write: (owner, amount before, amount written).
    ///
    /// # Safety
    /// On the title's update thread; both gates passed.
    unsafe fn write_cash(&self, n: &dyn Natives, m: &Money, w: &Wallet, amount: i64) -> Result<(usize, i64, i64), String> {
        // SAFETY (for the block): forwarded; GET_ENTITY_MODEL takes the player's two slots, and
        // `owner` is what the inventory getter gave.
        unsafe {
            let me = super::me(n)?;
            let model = call(n, nat::GET_ENTITY_MODEL, &[me[0], me[1]])?[0];
            if !w.players.contains(&model) {
                return Err("story mode only: play as one of the two protagonists".to_owned());
            }
            let owner = self.inventory_owner(m);
            if owner < 0x10000 {
                return Err("the player's inventory was not given".to_owned());
            }
            let (item, before) = self.cash_item(m, w, owner)?;
            tracing::info!(before = %before.describe(), "cheats engine: set cash");
            if !before.agree() {
                return Err(format!("the game's readings of the cash do not agree ({}); nothing written", before.describe()));
            }
            let after = new_amount(before.item, amount).ok_or_else(|| format!("you already carry ${}, the most Set cash sets is ${MAX_CASH}", before.item))?;
            if !mem::write(item + w.l.item_quantity, &after.to_le_bytes()) {
                return Err("the cash item's amount could not be written".to_owned());
            }
            let now = self.cash_item(m, w, owner).map_or_else(|why| format!("re-read failed: {why}"), |(_, r)| r.describe());
            let (cash, stash, bank, total) = (self.getter(w, "cash"), self.getter(w, "stash"), self.getter(w, "bank"), self.getter(w, "total"));
            // The HUD's "wallet updated" post, its signature checked, as the game's wallet handler
            // calls it: (total, cash, stash, bank).
            std::mem::transmute::<usize, unsafe extern "system" fn(i64, i64, i64, i64)>(self.rva(w.f("hud_update")))(total, cash, stash, bank);
            tracing::info!(wrote = after, was = before.item, right_after = %now, "cheats engine: set cash written; the HUD may redraw only on the next purchase");
            Ok((owner, before.item, after))
        }
    }

    /// Set cash, after [`RECHECK`]: the amount read again.
    ///
    /// # Safety
    /// On the title's update thread.
    unsafe fn keep_cash(&self, m: &Money, now: Instant, lines: &mut Vec<String>) {
        let (owner, wrote, before) = match &self.state().recheck {
            Some(r) if now.saturating_duration_since(r.at) >= RECHECK => (r.owner, r.wrote, r.before),
            _ => return,
        };
        self.state().recheck = None;
        let Ok(w) = self.wallet.as_ref() else { return };
        // SAFETY: forwarded; the same owner if the inventory getter still gives it.
        let line = if unsafe { self.inventory_owner(m) } != owner {
            "Set cash: not checked again, the player's inventory changed.".to_owned()
        } else {
            // SAFETY: as above.
            match unsafe { self.cash_item(m, w, owner) } {
                Err(why) => format!("Set cash: the check again failed: {why}."),
                Ok((_, r)) if r.item == wrote && r.agree() => format!("Set cash: ${wrote} kept {} s later.", RECHECK.as_secs()),
                Ok((_, r)) => format!(
                    "Set cash: NOT kept: wrote ${wrote} (was ${before}), {} s later {}{}.",
                    RECHECK.as_secs(),
                    r.describe(),
                    if r.item <= CASH_CAP { "; the game seems to put it back" } else { "" }
                ),
            }
        };
        tracing::info!(%line, "cheats engine: set cash");
        lines.push(line);
    }

    /// Money's work each update.
    ///
    /// # Safety
    /// On the title's update thread.
    pub(super) unsafe fn keep_money(&self, n: &dyn Natives, now: Instant, lines: &mut Vec<String>) {
        let Ok(m) = self.money.as_ref() else { return };
        let (cash, recheck) = {
            let state = self.state();
            (state.cash.is_some(), state.recheck.is_some())
        };
        // SAFETY: forwarded.
        unsafe {
            if recheck {
                self.keep_cash(m, now, lines);
            } else if cash {
                self.keep_add(n, m, lines);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_tops_up_to_the_cash_limit_and_refuses_at_it() {
        assert_eq!(top_up(0, 10_000), Ok(10_000));
        assert_eq!(top_up(0, 10_000_000), Ok(CASH_CAP));
        assert_eq!(top_up(15_000, 10_000), Ok(5_000));
        assert_eq!(top_up(19_999, 1), Ok(1));
        assert_eq!(top_up(CASH_CAP, 1), Err(CASH_CAP));
        assert_eq!(top_up(25_000, 100_000), Err(25_000));
        assert_eq!(top_up(0, -5), Ok(0));
    }

    #[test]
    fn set_cash_adds_up_to_two_million() {
        assert_eq!(new_amount(20_000, 100_000), Some(120_000));
        assert_eq!(new_amount(20_000, 10_000_000), Some(MAX_CASH));
        assert_eq!(new_amount(1_990_000, 100_000), Some(MAX_CASH));
        assert_eq!(new_amount(MAX_CASH, 10_000), None);
        assert_eq!(new_amount(3_000_000, 10_000), None);
        assert_eq!(new_amount(0, 0), None);
    }

    #[test]
    fn readings_must_all_agree() {
        let r = Readings { item: 20_000, balance: Some(20_000), cash: Some(20_000) };
        assert!(r.agree());
        assert!(!Readings { cash: Some(19_000), ..r }.agree());
        assert!(!Readings { balance: None, ..r }.agree());
        assert!(r.describe().contains("cash getter $20000"));
    }

    #[test]
    fn the_layouts_read_from_made_up_lines() {
        let mut text = String::new();
        for (i, f) in ["item_quantity", "item_definition", "definition_hash", "owner_id", "owner_storage", "element_list", "element_count", "callback_invoke", "callback_copy", "callback_destroy", "callback_size"].iter().enumerate() {
            text += &format!("wallet.{f} = {}\n", i * 8);
        }
        let d = Data::parse(&text).unwrap();
        let l = WalletLayout::load(&d).unwrap();
        assert_eq!((l.item_quantity, l.callback_size), (0, 80));
        assert!(Money::load(&d).unwrap_err().contains("money.build"));
    }
}
