---
name: react-native-expo
description: Build robust Expo Router applications for ID FIXR roles.
---
# Expo rules
Use Expo Router route groups for auth and role shells; typed params and native navigation semantics. Share tokens and contracts, not web layout code. Respect safe areas, back behavior, text scaling, dark/high-contrast settings, 44px targets and iOS/Android differences.

Ask camera, photo, notification and always-location permission only at the feature moment with rationale, denial recovery and settings deep-link. Store refresh credentials only in SecureStore; never AsyncStorage. Treat network as unreliable: queue only idempotent operations, show sync state, preserve job evidence locally and resolve conflicts explicitly. Compress/verify photo uploads. Location tracking needs visible state, bounded frequency and lifecycle cleanup. Push handlers must be idempotent; maps and external navigation need fallbacks.

Checklist: Expo Go compatibility documented; ports unique; LAN API configured; offline/permission states tested; keyboard/safe-area/device sizes checked; no secrets in bundle; typecheck/export and device smoke test completed.
