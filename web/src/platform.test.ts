import { describe, expect, it } from 'vitest';
import { cameraBackendLabel, noCamerasText, parsePlatform, transportLabel } from './platform';

describe('NFR-PORT-001 platform names in the UI', () => {
  it('nfr_port_001_reads_the_platform_of_api_v1_info', () => {
    expect(
      parsePlatform({ name: 'OOSST', platform: { os: 'windows', camera_backend: 'media_foundation' } }),
    ).toEqual({ os: 'windows', camera_backend: 'media_foundation' });
    // An older station has no platform object; the UI then names no back end.
    expect(parsePlatform({ name: 'OOSST' })).toBeNull();
    expect(parsePlatform(null)).toBeNull();
    expect(parsePlatform({ platform: { os: 3 } })).toBeNull();
  });

  it('nfr_port_001_names_the_real_camera_back_end', () => {
    expect(cameraBackendLabel('v4l2')).toBe('V4L2');
    expect(cameraBackendLabel('media_foundation')).toBe('Media Foundation');
    expect(cameraBackendLabel('simulator')).toBe('Simulator');
    expect(cameraBackendLabel('none')).toBe('No camera support');
    // Unknown or missing: a neutral name, never a Linux name.
    expect(cameraBackendLabel(null)).toBe('Camera');
    expect(cameraBackendLabel('future_backend')).toBe('future_backend');
  });

  it('nfr_port_001_the_empty_camera_list_names_the_back_end', () => {
    expect(noCamerasText('media_foundation')).toBe('No cameras found (Media Foundation)');
    expect(noCamerasText('v4l2')).toBe('No cameras found (V4L2)');
    expect(noCamerasText(null)).toBe('No cameras found');
  });

  it('nfr_port_001_device_cards_name_the_transport', () => {
    expect(transportLabel('v4l2')).toBe('V4L2');
    expect(transportLabel('media_foundation')).toBe('Media Foundation');
    expect(transportLabel('simulator')).toBe('Simulator');
    // Other transports (audio, ble) keep their id.
    expect(transportLabel('audio')).toBe('audio');
    expect(transportLabel('ble')).toBe('ble');
  });
});
