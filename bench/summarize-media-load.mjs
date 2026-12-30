import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';

const directory = process.argv[2];
assert.ok(directory, 'Pass a load test run directory.');
const report = JSON.parse(await readFile(join(directory, 'webrtc.json'), 'utf8'));
const [header, ...lines] = (await readFile(join(directory, 'process.csv'), 'utf8')).trim().split(/\r?\n/);
const keys = header.replace(/^\uFEFF/, '').split(',');
const timeline = lines.map(line => Object.fromEntries(line.split(',').map((value, i) => [keys[i], Number(value)])));
const series = timeline.filter(({ time }) => time >= report.measureFrom && time <= report.measureTo);
assert.ok(series.length >= 3 && series.every(row => Object.values(row).every(Number.isFinite)));
const first = series[0];
const last = series.at(-1);
const elapsedMs = last.time - first.time;
assert.ok(elapsedMs > 0 && last.sfuEgress > first.sfuEgress, 'Missing LiveKit byte counters.');

const round = value => Math.round(value * 100) / 100;
function percentile(values, fraction) {
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.ceil(sorted.length * fraction) - 1];
}

function rates(key, multiplier) {
  const values = series.slice(1).map((sample, i) => {
    const previous = series[i];
    return (sample[key] - previous[key]) * multiplier / (sample.time - previous.time);
  });
  return {
    mean: round((last[key] - first[key]) * multiplier / elapsedMs),
    p95: round(percentile(values, 0.95)),
    peak: round(Math.max(...values)),
  };
}

function processStats(prefix) {
  const memory = series.map(sample => sample[prefix + 'WorkingSet'] / 1024 ** 2);
  return {
    idleWorkingSetMiB: round(timeline[0][prefix + 'WorkingSet'] / 1024 ** 2),
    meanWorkingSetMiB: round(memory.reduce((sum, value) => sum + value, 0) / memory.length),
    peakWorkingSetMiB: round(Math.max(...memory)),
    cpuPercentOfOneLogicalCore: rates(prefix + 'CpuMs', 100),
  };
}

function hostCpuPercent() {
  // The CSV stores milliseconds. Rounding both cumulative counters can add
  // one millisecond to the busy delta when a sampling interval has no idle time.
  const usage = (current, previous) => Math.min(100, 100 *
    (current.hostBusyMs - previous.hostBusyMs) / (current.hostTotalMs - previous.hostTotalMs));
  const intervals = series.slice(1).map((sample, index) => {
    return usage(sample, series[index]);
  });
  return {
    mean: round(usage(last, first)),
    p95: round(percentile(intervals, 0.95)),
    peak: round(Math.max(...intervals)),
  };
}

function trackStats(source) {
  const start = report.samples[0].guests;
  const end = report.samples.at(-1).guests;
  const subscribers = end.map((guest, i) => {
    const old = start[i].tracks[source];
    const current = guest.tracks[source];
    assert.ok(old && current && old.id === current.id, 'A measured track must remain attached and keep its stream ID.');
    return {
      bytes: current.bytes - old.bytes,
      lost: Math.max(0, current.lost - old.lost),
      frames: current.frames - old.frames,
      dropped: current.dropped - old.dropped,
      freezes: current.freezes - old.freezes,
      width: current.width,
      height: current.height,
    };
  });
  const measuredSeconds = (report.measureTo - report.measureFrom) / 1000;
  const sum = key => subscribers.reduce((total, subscriber) => total + (subscriber[key] || 0), 0);
  const stats = {
    receiving: report.delivery[source],
    totalRtpMbps: round(sum('bytes') * 8 / measuredSeconds / 1e6),
    receiverPacketsLost: sum('lost'),
  };
  if (source !== 'microphone') {
    Object.assign(stats, {
      leastDecodedFps: round(Math.min(...subscribers.map(track => track.frames / measuredSeconds))),
      medianDecodedFps: round(percentile(subscribers.map(track => track.frames / measuredSeconds), 0.5)),
      framesDropped: sum('dropped'),
      freezeEvents: sum('freezes'),
      lastFrameSizes: [...new Set(subscribers.map(track => `${track.width}x${track.height}`))].sort(),
    });
  }
  return stats;
}

const summary = {
  browser: report.browser,
  logicalProcessors: Number(process.env.CLASSROOM_LOAD_PROCESSORS) || null,
  teachers: 1,
  guests: report.guestCount,
  guestJoinBatch: report.joinBatch,
  measuredSeconds: round(elapsedMs / 1000),
  samples: series.length,
  guestConnectionMsFromJoin: {
    median: percentile(report.joinMs, 0.5), p95: percentile(report.joinMs, 0.95), max: Math.max(...report.joinMs),
  },
  classroom: processStats('app'),
  livekit: processStats('sfu'),
  wholeHostCpuPercent: hostCpuPercent(),
  livekitPacketMbps: {
    ingress: rates('sfuIngress', 0.008), egress: rates('sfuEgress', 0.008),
    retransmittedEgress: rates('sfuResent', 0.008),
  },
  sourceStats: Object.fromEntries(['microphone', 'camera', 'screen'].map(source => [source, trackStats(source)])),
  iceProtocols: [...new Set(report.samples.flatMap(({ teacher, guests }) =>
    [teacher, ...guests].flatMap(peer => peer.transports.map(transport => transport.protocol).filter(Boolean))))],
  publisherVideoQualityLimits: [...new Set(report.samples.flatMap(({ teacher }) =>
    teacher.outbound.filter(layer => layer.kind === 'video').map(layer => layer.qualityLimit).filter(Boolean)))],
};
const mediaFirst = report.samples[0];
const mediaLast = report.samples.at(-1);
const startPeers = [mediaFirst.teacher, ...mediaFirst.guests];
const endPeers = [mediaLast.teacher, ...mediaLast.guests];
const appHttpBytes = endPeers.reduce((sum, peer, i) => sum + peer.httpBytes - startPeers[i].httpBytes, 0);
summary.classroomHttpResponseMbps = round(appHttpBytes * 0.008 / (report.measureTo - report.measureFrom));
const sdkDownloads = endPeers.flatMap(peer => peer.sdk ?? []);
assert.equal(sdkDownloads.length, endPeers.length, 'Every browser must record its SDK download.');
summary.coldSdkDownload = {
  totalBodyBytes: sdkDownloads.reduce((sum, download) => sum + download.bytes, 0),
  p95Ms: round(percentile(sdkDownloads.map(download => download.durationMs), 0.95)),
};
await writeFile(join(directory, 'summary.json'), JSON.stringify(summary, null, 2) + '\n');
console.log(JSON.stringify(summary, null, 2));
