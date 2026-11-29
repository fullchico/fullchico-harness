export type Gate = { name: string; state: 'ok' | 'owner' | 'reviewing' | 'rejected' | 'pending'; rejections: number; limit: number; by: string; note: string; terminal: string }

export type Agent = { name: string; role: string; state: 'working' | 'owner' | 'ended'; tail: string[]; model: string }

export type Trip = {
  demand: string
  trip: string
  folder: string
  here: boolean
  branch: string
  accepted: boolean
  planned: boolean
  departed: boolean
  departedAt: number
  models: { orchestrator: string; executors: string; reviewers: string }
  tickets: { done: number; total: number }
  adjustments: { done: number; total: number; open: string[] }
  stage: 'station' | 'path' | 'arrival'
  delivered: boolean
  gates: Gate[]
  agents: Agent[]
  work: { name: string; kind: 'ticket' | 'adjust'; state: 'done' | 'running' | 'open'; by: string; terminal: string }[]
}

export type Snapshot = { project: string; at: number; station: boolean; trips: Trip[]; delivered: { demand: string; trip: string; at: number }[]; fired: string[]; memoryPending: string[] }

declare module 'claude-code' {
  interface PluginState {
    tr: { snapshot: Snapshot | null; isDetailed: boolean }
  }
}
