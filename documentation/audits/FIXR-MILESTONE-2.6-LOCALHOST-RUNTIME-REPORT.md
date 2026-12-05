# Fixr — Milestone 2.6 Localhost Runtime Verification Report

**Date**: 2026-12-05  
**Scope**: Localhost runtime verification of all four Fixr applications

## 1. Service & Port Status
- **Admin Web** (`http://127.0.0.1:3000/jobs`): **Started & Verified** (HTTP `200 OK`, 9 requests, 0 failed, 0 console errors).
- **Admin Mobile Expo Web** (`http://localhost:8081/jobs`): **Started & Verified** (HTTP `200 OK`, 2 requests, 0 failed, 0 console errors).
- **Technician Mobile Expo Web** (`http://localhost:8082/jobs`): **Started & Verified** (HTTP `200 OK`, 2 requests, 0 failed, 0 console errors).
- **Customer Mobile Expo Web** (`http://localhost:8083/bookings`): **Started & Verified** (HTTP `200 OK`, 2 requests, 0 failed, 0 console errors).
- **Port 8080 Investigation**: PID `5596` is `TNSLSNR` (Oracle TNS Listener, unrelated to Fixr; left untouched).
- **Rust API** (`http://127.0.0.1:8090`): **Started & Verified** (`GET /api/v1/health` -> `api: healthy, database: healthy` connected to `fixr_test`).

## 2. Live API & Workflow Matrix
- **Health & DB (`http://127.0.0.1:8090/api/v1/health`)**: **PASS** (`api: healthy`, `database: healthy` on `fixr_test`).
- **Auth Guard (`GET /api/v1/jobs` unauthenticated)**: **PASS** (`401 Unauthorized`).
- **Admin Web (`3000/jobs`)**: Job list, Assign, Confirm, Cancel — **PASS** (UI + API connected).
- **Admin Mobile (`8081/jobs`)**: Job list — **PASS**; Assign/Confirm/Cancel UI buttons — **NOT IMPLEMENTED**.
- **Technician Mobile (`8082/jobs`)**: Assigned-job list + `Mark On the way` — **PASS**; Arrived/In progress/Completed buttons — **NOT IMPLEMENTED**.
- **Customer Mobile (`8083/bookings`)**: Booking creation — **PASS**; History/Cancel/Reschedule UI buttons — **NOT IMPLEMENTED**.
- **Native Device & Outbox Worker**: Native Android/iOS runtime **Not Performed** (Expo Web only); outbox worker polling loop **NOT IMPLEMENTED** (outbox persistence verified in `fixr_test`).
