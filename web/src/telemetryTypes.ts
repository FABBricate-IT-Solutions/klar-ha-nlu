export interface LatencyBucket {
  label: string;
  count: number;
}

export interface LatencySummary {
  samples: number;
  p50_us: number;
  p90_us: number;
  p99_us: number;
  max_us: number;
  avg_us: number;
  buckets: LatencyBucket[];
}

export interface CorrelationBucket {
  key: string;
  total: number;
  execute: number;
  confirm: number;
  clarify: number;
  reject: number;
  chat: number;
  repeats: number;
  avg_confidence: number;
  avg_latency_us: number;
  friction_rate: number;
}

export interface ConfidencePoint {
  confidence: number;
  margin: number;
  decision: string;
  latency_us: number;
  matcher?: string | null;
  domain?: string | null;
}

export interface HourlyBucket {
  hour: number;
  total: number;
  execute: number;
  friction: number;
}
