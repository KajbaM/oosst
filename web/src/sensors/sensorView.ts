import { boolCodec } from '../viewSettings';

/**
 * The view setting `oosst.v1.view.live.sensor_values`: the Live view of this
 * browser shows the sensor values (FR-SEN-009). A new browser does not show them.
 */
export const SENSOR_VALUES_VIEW = ['live', 'sensor_values', boolCodec, false] as const;
