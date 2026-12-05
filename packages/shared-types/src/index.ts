export const JOB_STATUSES=['requested','quoted','confirmed','assigned','on_the_way','arrived','in_progress','completed','paid','reviewed','rescheduled','on_hold','cancelled','disputed'] as const;
export type JobStatus=(typeof JOB_STATUSES)[number];
export type Role='customer'|'technician'|'supervisor'|'admin'|'owner';
export interface ApiHealth {api:'healthy';database:'healthy'|'unhealthy';}

export const FIXR_APPLICATIONS=['admin_web','admin_mobile','technician_mobile','customer_mobile'] as const;
export type FixrApplication=(typeof FIXR_APPLICATIONS)[number];

export const SOURCE_MODULES=[
  'A1','A2','A3','A4','A5','A6','A7','A8','A9','A10','A11','A12','A13','A14',
  'S1','S2','S3','S4','S5','S6','S7','S8','S9','S10','S11',
  'P1','P2','P3','P4','P5','P6','P7','P8','P9','P10',
] as const;
export type SourceModule=(typeof SOURCE_MODULES)[number];

export type RequirementStatus='not_started'|'planned'|'in_progress'|'implemented'|'verified'|'deferred_approved';

export interface ApiErrorBody {code:string;message:string;correlation_id?:string;field_errors?:Readonly<Record<string,readonly string[]>>;}
export interface ApiErrorEnvelope {error:ApiErrorBody;}

export interface RealtimeEventEnvelope<TPayload=unknown>{
  event_id:string;
  event_type:string;
  schema_version:number;
  occurred_at:string;
  operating_unit_id:string;
  aggregate_type:string;
  aggregate_id:string;
  aggregate_version:number;
  sequence:number;
  trace_id:string;
  payload:TPayload;
}
