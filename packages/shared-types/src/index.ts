export const JOB_STATUSES=['requested','quoted','confirmed','assigned','on_the_way','arrived','in_progress','completed','paid','reviewed','rescheduled','on_hold','cancelled','disputed'] as const;
export type JobStatus=(typeof JOB_STATUSES)[number];
export type Role='customer'|'technician'|'supervisor'|'admin'|'owner';
export interface ApiHealth {api:'healthy';database:'healthy'|'unhealthy';}
