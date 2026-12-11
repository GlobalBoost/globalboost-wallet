// Types shared with the Rust backend (src-tauri/src/commands). Amounts are integer satoshis.

export type Sats = number;
export type Network = 'mainnet' | 'testnet' | 'signet' | 'regtest';
export type Backend = 'local_node' | 'remote_node' | 'bundled_node';
export type TorMode = 'off' | 'builtin' | 'external';

export interface AppError {
  code: string;
  message: string;
  detail?: string | null;
}

export interface AppInfo {
  version: string;
  tor_embedded: boolean;
  platform: string;
  cpus: number;
  miner_bundled: boolean;
  node_bundled: boolean;
}

export interface Settings {
  version: number;
  first_run_done: boolean;
  node: {
    backend: Backend;
    network: Network;
    datadir: string;
    url: string;
    rpc_user: string;
    rpc_password: string;
    prune_mib: number;
    wallet: string;
  };
  tor: { mode: TorMode; external_proxy: string };
  appearance: {
    theme: 'dark' | 'light';
    font_scale: number;
    ui_scale: number;
    high_contrast: boolean;
    reduce_motion: boolean;
    advanced_mode: boolean;
    unit: 'BSTY' | 'sats';
  };
  ordinals: { enabled: boolean; server_url: string; protect_inscriptions: boolean };
  ai: { scope: 'this_computer' | 'local_network'; default_endpoint: string; default_model: string; web_search: boolean; searxng_url: string };
  miner: { threads: number; pool_url: string; pool_user: string; pool_password: string; cpu_priority: number };
  boostr: { enabled: boolean; confirm_before_open: boolean };
}

export interface NodeStatus {
  connected: boolean;
  backend: Backend | null;
  network: string;
  blocks: number;
  headers: number;
  progress: number;
  syncing: boolean;
  peers: number;
  version: string;
  onion_peers: boolean;
  pruned: boolean;
  via_tor: boolean;
  warnings: string[];
  error: AppError | null;
  wallet: string | null;
  /** The built-in node is starting: what it is doing now. The wallet connects when it is ready. */
  starting: string | null;
}

/** Everything the Node screen shows about the built-in node. */
export interface NodeDetails {
  included: boolean;
  in_use: boolean;
  state: 'stopped' | 'starting' | 'running' | 'stopping' | 'failed';
  message: string | null;
  network: string;
  datadir: string;
  rpc_port: number;
  /** MiB of old blocks kept; 0 keeps every block. */
  prune_mib: number;
  disk_bytes: number;
  blocks_bytes: number;
  pruned: boolean;
  prune_height: number | null;
  blocks: number;
  headers: number;
  progress: number;
  syncing: boolean;
  peers: number;
  peers_out: number;
  tor: boolean;
  version: string;
  uptime_secs: number;
  adopted: boolean;
  log_tail: string[];
}

export interface WalletAddress {
  address: string;
  label: string;
  received: Sats;
}

export interface LocalNodeProbe {
  datadir: string | null;
  datadir_exists: boolean;
  cookie_found: boolean;
  conf_found: boolean;
  rpc_port: number;
}

export interface TorStatus {
  mode: TorMode;
  state: 'off' | 'starting' | 'ready' | 'error';
  progress?: number;
  message?: string;
  proxy_url: string | null;
}

export interface WalletList {
  loaded: string[];
  on_disk: string[];
  current: string | null;
}

export interface WalletOverview {
  name: string;
  spendable: Sats;
  pending: Sats;
  immature: Sats;
  watch_only_total: Sats | null;
  encrypted: boolean;
  locked: boolean;
  unlocked_until: number | null;
  watch_only: boolean;
  external_signer: boolean;
  descriptors: boolean;
  tx_count: number;
  frozen_count: number;
  inscription_count: number;
}

export interface Utxo {
  outpoint: string;
  txid: string;
  vout: number;
  address: string | null;
  address_kind: string | null;
  address_label: string | null;
  label: string | null;
  amount: Sats;
  confirmations: number;
  frozen: boolean;
  spendable: boolean;
  safe: boolean;
  inscriptions: string[];
}

export interface Tx {
  txid: string;
  amount: Sats;
  fee: Sats | null;
  confirmations: number;
  time: number;
  height: number | null;
  category: 'receive' | 'send' | 'self' | 'generate' | 'immature' | 'orphan' | string;
  address: string | null;
  label: string | null;
  replaceable: boolean;
  abandoned: boolean;
}

export interface NewAddress {
  address: string;
  uri: string;
  kind: string;
}

export interface AddressCheck {
  valid: boolean;
  kind: string | null;
  mine: boolean;
  message: string | null;
}

export interface PsbtInput {
  outpoint: string;
  amount: Sats | null;
  address: string | null;
  mine: boolean;
  signed: boolean;
  label: string | null;
  inscriptions: string[];
}

export interface PsbtOutput {
  index: number;
  address: string | null;
  script_type: string;
  amount: Sats;
  mine: boolean;
  change: boolean;
  label: string | null;
}

export interface InscriptionFlow {
  inscription_id: string;
  from_input: number;
  to: 'output' | 'fee';
  output_index: number | null;
  to_own_wallet: boolean;
}

export interface Warning {
  level: 'danger' | 'caution' | 'info';
  message: string;
}

export interface PsbtView {
  psbt: string;
  txid: string;
  inputs: PsbtInput[];
  outputs: PsbtOutput[];
  fee: Sats | null;
  vsize: number | null;
  fee_rate: number | null;
  complete: boolean;
  next: string;
  signed_inputs: number;
  replaceable: boolean;
  locktime: number;
  inscription_flows: InscriptionFlow[];
  warnings: Warning[];
  sending_total: Sats;
}

export interface FeeEstimates {
  fast: number;
  normal: number;
  slow: number;
  source: string;
}

export interface SendRequest {
  recipients: { address: string; amount_sats: Sats; subtract_fee: boolean; label?: string }[];
  inputs: string[];
  fee_rate: number | null;
  conf_target: number | null;
  allow_inscribed_inputs: boolean;
  replaceable: boolean;
}

export interface Cosigner {
  label: string;
  fingerprint: string;
  path: string;
  xpub: string;
}

export interface MultisigSpec {
  name: string;
  threshold: number;
  script: 'wsh' | 'sh_wsh' | 'tr';
  cosigners: Cosigner[];
}

export interface MultisigPreview {
  receive_descriptor: string;
  change_descriptor: string;
  first_addresses: string[];
  config_file: string;
}

export interface InternalMiner {
  generate: boolean;
  genproclimit: number;
  hashespersec: number;
  state: string;
  address: string;
  blocksfound: number;
  blocksstale: number;
  lastblockheight: number | null;
  lastblocktime: number | null;
  totalhashes: number;
  codepath: string;
  sha256: string;
  uptime: number;
}

export interface PoolStats {
  connected: boolean;
  pool_url: string | null;
  user: string | null;
  code_path: string | null;
  sha256: string | null;
  hashrate: number;
  hashrate_15m: number | null;
  accepted: number;
  submitted: number;
  stale: number;
  efficiency: number | null;
  block_candidates: number;
  last_error: string | null;
  height: number | null;
}

export interface PoolSnapshot {
  running: boolean;
  started_at: number | null;
  exit_code: number | null;
  threads: number;
  stats: PoolStats;
  log_tail: string[];
}

export interface MinerStatus {
  cpus: number;
  solo_supported: boolean;
  solo: InternalMiner | null;
  network_hashrate: number | null;
  difficulty: number | null;
  height: number | null;
  expected_block_secs: number | null;
  solo_state_text: string;
  /** New coins in the next block, in BSTY (before fees). */
  block_reward: number | null;
  /** Average BSTY per day at the current hashrate. */
  solo_bsty_per_day: number | null;
  /** Same for pool mining, before the pool's fee. */
  pool_bsty_per_day: number | null;
  node_syncing: boolean;
  solo_log: string[];
  pool: PoolSnapshot;
  pool_binary_found: boolean;
}

export interface PoolConfig {
  url: string;
  user: string;
  password: string;
  threads: number;
  cpu_priority: number;
  tls_verify: boolean;
}

export type InscriptionKind = 'image' | 'text' | 'html' | 'svg' | 'json' | 'audio' | 'video' | 'model' | 'pdf' | 'other';

export interface InscriptionCard {
  id: string;
  number: number;
  contentType: string | null;
  kind: InscriptionKind;
  contentLength: number | null;
  genesisHeight: number | null;
  genesisTime: number | null;
  location: string | null;
  outputValue: number | null;
  address?: string | null;
  brc20?: unknown;
}

export interface InscriptionDetail {
  id: string;
  number: number;
  contentType: string | null;
  contentLength: number | null;
  kind: InscriptionKind;
  contentAvailable: boolean;
  genesis: { txid: string; height: number | null; time: number | null; fee: number | null };
  location: { txid: string; vout: number; offset: number; satpoint: string } | null;
  lost: boolean;
  address: string | null;
  outputValue: number | null;
  sat: number | string | null;
  satInfo: { rarity?: string; name?: string; [k: string]: unknown } | null;
  metaprotocol: string | null;
  parents: { id: string; number: number | null }[];
  children: { id: string; number: number | null }[];
  transferCount: number | null;
  confirmations: number | null;
  previous: string | null;
  next: string | null;
}

export interface InscriptionTransfer {
  kind: 'genesis' | 'transfer';
  txid: string;
  height: number | null;
  time: number | null;
  satpoint: string | null;
  address: string | null;
  value: number | null;
  lost: boolean;
}

export interface InscriptionsPage {
  total: number;
  page: number;
  limit: number;
  inscriptions: InscriptionCard[];
}

export interface WalletInscriptions {
  inscriptions: InscriptionCard[];
  protected_now: number;
  addresses_checked: number;
}

export interface MempoolView {
  summary: {
    count: number;
    vsize: number;
    totalFees: number;
    minFeeRate: number;
    projectedBlocks: { index: number; txCount: number; vsize: number; totalFees: number; medianFee: number; feeRange: number[] }[];
    recommended: { fastestFee: number; halfHourFee: number; hourFee: number; economyFee: number; minimumFee: number };
    updatedAt: number;
  };
  recent: { txid: string; vsize: number; fee: number; feeRate: number; time: number; value: number; inscriptions: number }[];
  server: string;
}

export interface TransferPlan {
  inputs: { txid: string; vout: number; value: number; kind: string; inscribed: boolean }[];
  outputs: { address: string; value: number; role: 'padding' | 'recipient' | 'change' }[];
  fee: number;
  vsize: number;
  recipient_index: number;
}

export interface AiEndpoint {
  name: string;
  base_url: string;
  models: string[];
}

export interface ChatMessage {
  role: 'system' | 'user' | 'assistant';
  content: string;
}

export interface ChatResult {
  content: string;
  cancelled: boolean;
  elapsed_ms: number;
}

export interface ImportReport {
  imported: number;
  skipped: number;
}

export interface PaperImport {
  address: string;
  legacy_format: boolean;
  rescanning: boolean;
}
