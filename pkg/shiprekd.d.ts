/* tslint:disable */
/* eslint-disable */

export function api_buy_upgrade(upgrade_id: string): string;

export function api_craft_recipe(recipe_id: number): boolean;

export function api_cycle_build_part(): string;

export function api_demolish_building(): void;

export function api_fish_action(): string;

export function api_get_craftables(search: string, category: string): string;

export function api_get_inventory(): string;

export function api_get_local_sync_state(): string;

export function api_load_meshes_bin(bytes: Uint8Array | number[]): number;

export function api_load_world_json(json: string): boolean;

export function api_pin_recipe(recipe_id: number): void;

export function api_quick_eat(): boolean;

export function api_remove_peer(name: string): void;

export function api_respawn(): void;

export function api_rotate_build(): void;

export function api_save_world_json(): string;

export function api_select_build_part(key: string): void;

export function api_set_build_mode(enabled: boolean): void;

export function api_set_graphics(preset: string, jitter: boolean): void;

export function api_set_pipeline_flags(bloom: boolean, shadows: boolean, fog: boolean): void;

export function api_start_game(world_id: string, skip_cutscene: boolean): void;

export function api_toggle_build_snap(): boolean;

export function api_touch_input(mx: number, my: number, ldx: number, ldy: number, jump: boolean, atk: boolean, interact: boolean, build: boolean, throttle: number): void;

export function api_trigger_chaos(kind: string): void;

export function api_trigger_emote(emote_id: number): void;

export function api_update_peer(name: string, x: number, y: number, z: number, yaw: number, emote: number): void;

export function api_use_item(item_id: number): string;

export function start(): void;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly api_buy_upgrade: (a: number, b: number) => [number, number];
    readonly api_craft_recipe: (a: number) => number;
    readonly api_cycle_build_part: () => [number, number];
    readonly api_demolish_building: () => void;
    readonly api_fish_action: () => [number, number];
    readonly api_get_craftables: (a: number, b: number, c: number, d: number) => [number, number];
    readonly api_get_inventory: () => [number, number];
    readonly api_get_local_sync_state: () => [number, number];
    readonly api_load_meshes_bin: (a: number, b: number) => number;
    readonly api_load_world_json: (a: number, b: number) => number;
    readonly api_pin_recipe: (a: number) => void;
    readonly api_quick_eat: () => number;
    readonly api_remove_peer: (a: number, b: number) => void;
    readonly api_respawn: () => void;
    readonly api_rotate_build: () => void;
    readonly api_save_world_json: () => [number, number];
    readonly api_select_build_part: (a: number, b: number) => void;
    readonly api_set_build_mode: (a: number) => void;
    readonly api_set_graphics: (a: number, b: number, c: number) => void;
    readonly api_set_pipeline_flags: (a: number, b: number, c: number) => void;
    readonly api_start_game: (a: number, b: number, c: number) => void;
    readonly api_toggle_build_snap: () => number;
    readonly api_touch_input: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => void;
    readonly api_trigger_chaos: (a: number, b: number) => void;
    readonly api_trigger_emote: (a: number) => void;
    readonly api_update_peer: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly api_use_item: (a: number) => [number, number];
    readonly start: () => void;
    readonly wasm_bindgen_6e24e3c36b627fd3___convert__closures_____invoke___f64______true_: (a: number, b: number, c: number) => void;
    readonly wasm_bindgen_6e24e3c36b627fd3___convert__closures_____invoke___web_sys_6600f3473844d453___features__gen_MouseEvent__MouseEvent______true_: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_6e24e3c36b627fd3___convert__closures_____invoke___web_sys_6600f3473844d453___features__gen_MouseEvent__MouseEvent______true__30: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_6e24e3c36b627fd3___convert__closures_____invoke_______true_: (a: number, b: number) => void;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_destroy_closure: (a: number, b: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
