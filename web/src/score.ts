export function formatScore(scoreTenths: number): string {
  return (scoreTenths / 10).toFixed(1);
}
