// Registro de tiempos de la interfaz: cada llamada de `call()` en api.ts
// guarda su duración en un anillo de 200 entradas (decisión N).
import type { PerfEntry } from './types';

const MAX_ENTRIES = 200;
const entries: PerfEntry[] = [];

export function recordUiPerf(op: string, ms: number): void {
  if (entries.length >= MAX_ENTRIES) entries.shift();
  entries.push({
    op,
    ms: Math.round(ms),
    at: new Date().toISOString(),
  });
}

export function uiPerfSnapshot(): PerfEntry[] {
  return [...entries];
}
