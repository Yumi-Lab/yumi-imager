export interface Board {
  id: string;
  name: string;
  brand: string;
  icon: string;
  os: OsImage[];
}

export interface OsImage {
  id: string;
  name: string;
  version: string;
  size: string;
  url: string;
  sha256: string;
}

export interface DiskInfo {
  device_path: string;
  short_name: string;
  size_bytes: number;
  model: string;
  is_removable: boolean;
  size_warning: boolean;
}

export type FlashState =
  | "downloading"
  | "extracting"
  | "writing"
  | "verifying"
  | "completed"
  | "failed"
  | "cancelled";

export interface FlashProgressEvent {
  flash_id: string;
  state: FlashState;
  bytes_done: number;
  bytes_total: number;
  speed_bps: number;
  eta_secs: number | null;
  message: string | null;
}

export interface Catalog {
  boards: Board[];
}
