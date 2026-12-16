'use client';

import { useState } from 'react';
import { motion } from 'motion/react';
import {
  ShieldAlert,
  Coins,
  Store,
  Gavel,
  Compass,
  Terminal,
  FileCode2,
  Swords,
} from 'lucide-react';

type TabId = 'modules' | 'commands' | 'configs';

const MODULES = [
  {
    title: 'Eco-Sword & Mace Rules',
    file: 'src/restrictions.rs',
    icon: ShieldAlert,
    summary:
      'Blocks CPvP (end_crystal placement/damage & respawn_anchor detonation forced to 0.0) and adds /lockend to seal The End dimension.',
  },
  {
    title: 'DonutSMP Economy',
    file: 'src/economy.rs',
    icon: Coins,
    summary:
      'UUID balances with compact formatting (1.5K, 240K, 3.2M), /bal, /pay, /baltop, /bounty, /bounties, /withdraw banknotes, and /eco.',
  },
  {
    title: 'Dynamic Shop & Sell GUIs',
    file: 'src/shop_gui.rs · src/sell_gui.rs',
    icon: Store,
    summary:
      '100% JSON-driven /shop (END, NETHER, GEAR, FOOD) with 9-slot Confirm Purchase, plus drop-in /sell chest, /sell hand, and /sellall.',
  },
  {
    title: 'Atomic Auction House',
    file: 'src/ah_gui.rs',
    icon: Gavel,
    summary:
      '54-slot /ah with atomic anti-dupe removal, 4 sort modes, Sign Editor search via PacketReceivedEvent, and My Listings reclaim.',
  },
  {
    title: 'Combat Tag, Homes, TPA & RTP',
    file: 'src/survival.rs',
    icon: Compass,
    summary:
      '15s Combat Tag with quit-kill drop penalty, 3s movement-cancelled warmup, 5 homes, /tpa, /spawn, and 3000x3000 safe /rtp.',
  },
  {
    title: 'Sidebar HUD & RGB Gradient',
    file: 'src/hud.rs · src/color.rs',
    icon: Swords,
    summary:
      'Per-character linear RGB interpolation from #7B2CBF to #F3E8FF for [HaruuMC], sidebar scoreboard, and tablist header/footer.',
  },
];

const COMMANDS = [
  { cmd: '/bal [player]', desc: 'Check balance and active bounty' },
  { cmd: '/pay <player> <amount>', desc: 'Transfer money safely (supports 1.5k, 2m)' },
  { cmd: '/baltop [page]', desc: 'Server wealth leaderboard' },
  { cmd: '/bounty <player> <amount> · /bounties', desc: 'Place or inspect player bounties' },
  { cmd: '/withdraw <amount>', desc: 'Withdraw cash into a redeemable banknote paper' },
  { cmd: '/shop · /sell [hand] · /sellall', desc: 'Open dynamic Shop GUI or sell items' },
  { cmd: '/ah · /ah sell <price> · /ah search <q>', desc: 'Browse, list, and search Auction House' },
  { cmd: '/sethome · /home · /delhome · /homes', desc: 'Manage up to 5 homes with 3s warmup' },
  { cmd: '/tpa · /tpaccept · /tpdeny · /spawn · /rtp', desc: 'Teleportation locked during Combat Tag' },
  { cmd: '/lockend · /eco · /haruu reload|setspawn', desc: 'Operator administration commands' },
];

const CONFIG_FILES = [
  {
    name: 'plugins/data/Haruu-Core/config.json',
    body: `{
  "end_locked": false,
  "starting_balance": 500.0,
  "rtp_radius": 1500,
  "rtp_require_generated_chunks": true,
  "combat_tag_seconds": 15,
  "teleport_warmup_seconds": 3,
  "ah_duration_seconds": 172800,
  "ah_listing_fee": 0.0,
  "spawn": null
}`,
  },
  {
    name: 'plugins/data/Haruu-Core/shop.json',
    body: `{
  "main_title": "&5&lHARUUMC &8| &dShop",
  "categories": [
    { "id": "end", "slot": 11, "icon": "minecraft:end_stone", "name": "&5&lEND" },
    { "id": "nether", "slot": 12, "icon": "minecraft:netherrack", "name": "&c&lNETHER" },
    { "id": "gear", "slot": 13, "icon": "minecraft:totem_of_undying", "name": "&6&lGEAR" },
    { "id": "food", "slot": 14, "icon": "minecraft:cooked_beef", "name": "&a&lFOOD" }
  ]
}`,
  },
  {
    name: 'plugins/data/Haruu-Core/prices.json',
    body: `{
  "prices": {
    "minecraft:cactus": 6.0,
    "minecraft:sugar_cane": 5.0,
    "minecraft:ender_pearl": 35.0,
    "minecraft:diamond": 120.0,
    "minecraft:netherite_ingot": 2200.0
  }
}`,
  },
];

export default function HaruuOverview() {
  const [tab, setTab] = useState<TabId>('modules');

  return (
    <main className="min-h-screen bg-[#0b0713] text-[#f3e8ff] selection:bg-[#7b2cbf] selection:text-white">
      <div className="mx-auto max-w-5xl px-6 py-14">
        <motion.section
          initial={{ opacity: 0, y: 12 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.35 }}
          className="border border-purple-500/25 bg-[#130c21]/90 p-8 shadow-2xl"
        >
          <p className="text-xs font-semibold uppercase tracking-[0.22em] text-purple-300/80">
            haruumc.vn · Pumpkin 0.3.0 (pumpkin:plugin@0.2.0)
          </p>
          <h1 className="mt-3 bg-gradient-to-r from-[#7B2CBF] via-[#C084FC] to-[#F3E8FF] bg-clip-text text-4xl font-extrabold tracking-tight text-transparent sm:text-5xl">
            HARUU-CORE
          </h1>
          <p className="mt-4 max-w-2xl text-sm leading-relaxed text-purple-100/80 sm:text-base">
            Rust WASM (<code className="text-purple-200">wasm32-wasip2</code>) core plugin crate
            for HaruuMC Eco-Sword &amp; Mace SMP, located at{' '}
            <code className="text-purple-200">haruu-core/</code>.
          </p>

          <div className="mt-6 flex flex-wrap gap-2 border-t border-purple-500/20 pt-6">
            <button
              type="button"
              onClick={() => setTab('modules')}
              className={`inline-flex items-center gap-2 border px-4 py-2 text-sm font-medium transition ${
                tab === 'modules'
                  ? 'border-purple-400 bg-[#7B2CBF]/40 text-white'
                  : 'border-purple-500/25 bg-[#19102b] text-purple-200/80 hover:border-purple-400/60'
              }`}
            >
              <FileCode2 className="h-4 w-4" />
              Rust Modules
            </button>
            <button
              type="button"
              onClick={() => setTab('commands')}
              className={`inline-flex items-center gap-2 border px-4 py-2 text-sm font-medium transition ${
                tab === 'commands'
                  ? 'border-purple-400 bg-[#7B2CBF]/40 text-white'
                  : 'border-purple-500/25 bg-[#19102b] text-purple-200/80 hover:border-purple-400/60'
              }`}
            >
              <Terminal className="h-4 w-4" />
              Commands
            </button>
            <button
              type="button"
              onClick={() => setTab('configs')}
              className={`inline-flex items-center gap-2 border px-4 py-2 text-sm font-medium transition ${
                tab === 'configs'
                  ? 'border-purple-400 bg-[#7B2CBF]/40 text-white'
                  : 'border-purple-500/25 bg-[#19102b] text-purple-200/80 hover:border-purple-400/60'
              }`}
            >
              <Store className="h-4 w-4" />
              JSON Configs
            </button>
          </div>
        </motion.section>

        {tab === 'modules' && (
          <section className="mt-6 grid gap-4 sm:grid-cols-2">
            {MODULES.map((mod) => {
              const Icon = mod.icon;
              return (
                <div
                  key={mod.title}
                  className="border border-purple-500/20 bg-[#130c21]/80 p-5"
                >
                  <div className="flex items-center gap-3">
                    <div className="flex h-9 w-9 items-center justify-center border border-purple-400/30 bg-[#7B2CBF]/25 text-purple-200">
                      <Icon className="h-4 w-4" />
                    </div>
                    <div>
                      <h2 className="font-semibold text-purple-50">{mod.title}</h2>
                      <p className="text-xs font-mono text-purple-300/70">{mod.file}</p>
                    </div>
                  </div>
                  <p className="mt-3 text-sm leading-relaxed text-purple-100/75">
                    {mod.summary}
                  </p>
                </div>
              );
            })}
          </section>
        )}

        {tab === 'commands' && (
          <section className="mt-6 border border-purple-500/20 bg-[#130c21]/80 p-6">
            <div className="divide-y divide-purple-500/15">
              {COMMANDS.map((item) => (
                <div
                  key={item.cmd}
                  className="flex flex-col justify-between gap-1 py-3 sm:flex-row sm:items-center"
                >
                  <code className="text-sm font-semibold text-purple-200">{item.cmd}</code>
                  <span className="text-sm text-purple-100/75">{item.desc}</span>
                </div>
              ))}
            </div>
          </section>
        )}

        {tab === 'configs' && (
          <section className="mt-6 grid gap-4">
            {CONFIG_FILES.map((cfg) => (
              <div
                key={cfg.name}
                className="border border-purple-500/20 bg-[#130c21]/80 p-5"
              >
                <p className="font-mono text-xs font-semibold text-purple-300">{cfg.name}</p>
                <pre className="mt-3 overflow-x-auto bg-[#090510] p-4 font-mono text-xs leading-relaxed text-purple-100">
                  {cfg.body}
                </pre>
              </div>
            ))}
          </section>
        )}
      </div>
    </main>
  );
}
