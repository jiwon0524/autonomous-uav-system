// Simulation-only state model. This module has no transport or vehicle access.
export type Command = 'ARM'|'DISARM'|'TAKEOFF'|'HOLD'|'LAND'|'RETURN'|'MANUAL'|'MODE';
