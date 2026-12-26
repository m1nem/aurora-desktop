'use client';

import { useEffect, useRef } from 'react';
import {
  nativeAudio,
  type AudioVisualizationLevels,
} from '@/lib/nativeAudio';
import {
  createReactivityState,
  updateVisualizerReactivity,
} from '@/lib/visualizerReactivity';
import { useToastStore } from '@/store/useToastStore';

interface FullModeVisualizerProps {
  trackKey: string;
  accentColor: string;
}

const zeroLevels = (): AudioVisualizationLevels => ({
  bass: 0,
  mid: 0,
  treble: 0,
  rms: 0,
});

export function FullModeVisualizer({
  trackKey,
  accentColor,
}: FullModeVisualizerProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const showToast = useToastStore((state) => state.showToast);

  useEffect(() => {
    const canvas = canvasRef.current;
    const root = canvas?.parentElement;
    const context = canvas?.getContext('2d');
    if (!canvas || !root || !context) return;

    let frameId = 0;
    let width = 0;
    let height = 0;
    let disposed = false;
    let lastTime = 0;
    let visualizationTimer = 0;
    const raw = zeroLevels();
    const reactivity = createReactivityState();
    const artwork = root.querySelector<HTMLElement>('[data-visualization-artwork]');
    const controls = root.querySelector<HTMLElement>('[data-visualization-controls]');
    // Start capture even while paused so resuming playback does not leave the
    // browser analyser detached. Native playback is analyzed inside Rust.
    const capture = nativeAudio.startVisualizationCapture();
    visualizationTimer = window.setInterval(() => {
      if (!disposed) void nativeAudio.refreshVisualization();
    }, 100);

    if (capture && !capture.supported) {
      showToast(
        'Audio visualization is unavailable for this browser audio source.'
      );
    }

    const resize = () => {
      const bounds = root.getBoundingClientRect();
      const pixelRatio = Math.min(window.devicePixelRatio || 1, 1.5);
      width = bounds.width;
      height = bounds.height;
      canvas.width = Math.max(1, Math.round(width * pixelRatio));
      canvas.height = Math.max(1, Math.round(height * pixelRatio));
      context.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0);
    };

    const drawWave = (
      x: number,
      y: number,
      lineWidth: number,
      amplitude: number,
      phase: number,
      alpha: number,
      glow: number
    ) => {
      if (lineWidth <= 0) return;
      context.lineWidth = Math.max(1, lineWidth);
      if (glow > 0.01) {
        context.globalAlpha = Math.min(0.22, alpha * 0.35);
        context.lineWidth = Math.max(1, lineWidth) * 3.2;
        context.beginPath();
        for (let point = 0; point <= 80; point += 1) {
          const ratio = point / 80;
          const px = x + ratio * lineWidth;
          const envelope = Math.sin(Math.PI * ratio);
          const py =
            y +
            Math.sin(ratio * Math.PI * 4 + phase) * amplitude * envelope;
          if (point === 0) context.moveTo(px, py);
          else context.lineTo(px, py);
        }
        context.stroke();
      }
      context.globalAlpha = Math.min(alpha, 0.62);
      context.lineWidth = Math.max(1, lineWidth);
      context.beginPath();
      for (let point = 0; point <= 80; point += 1) {
        const ratio = point / 80;
        const px = x + ratio * lineWidth;
        const envelope = Math.sin(Math.PI * ratio);
        const py =
          y +
          Math.sin(ratio * Math.PI * 4 + phase) * amplitude * envelope;
        if (point === 0) context.moveTo(px, py);
        else context.lineTo(px, py);
      }
      context.stroke();
    };

    const drawArtworkWave = (
      bounds: DOMRect,
      rootBounds: DOMRect,
      band: number,
      level: number,
      pulse: number
    ) => {
      const availablePadding = Math.max(
        3,
        Math.min(
          bounds.left - rootBounds.left,
          rootBounds.right - bounds.right,
          bounds.top - rootBounds.top,
          rootBounds.bottom - bounds.bottom
        ) - 2
      );
      // Bass hits push the outline outward; quiet sections settle close to the
      // artwork. The beat wobble makes individual hits non-identical.
      const padding = Math.min(
        availablePadding,
        2 +
          reactivity.bass * 4 +
          pulse * 15 +
          reactivity.beatFlash * 3 +
          Math.abs(reactivity.wobble) * pulse * 3
      );
      const left = bounds.left - rootBounds.left - padding;
      const right = bounds.right - rootBounds.left + padding;
      const top = bounds.top - rootBounds.top - padding;
      const bottom = bounds.bottom - rootBounds.top + padding;
      const amplitude =
        1.2 + level * 7 + pulse * 11 + Math.abs(reactivity.wobble) * pulse * 4;
      const phase =
        reactivity.phase * (0.7 + band * 0.35) +
        reactivity.wobble * (band + 1) * 0.9;
      const lineWidth = 1.1 + level * 1.5 + pulse * 1.4;
      const alpha = Math.min(0.68, 0.08 + level * 0.34 + pulse * 0.22);

      context.strokeStyle = accentColor;
      context.globalAlpha = alpha;
      context.lineWidth = lineWidth;
      context.beginPath();
      for (let side = 0; side < 4; side += 1) {
        for (let point = side === 0 ? 0 : 1; point <= 32; point += 1) {
          const ratio = point / 32;
          const envelope = Math.sin(Math.PI * ratio) ** 2;
          const irregularity =
            Math.sin(ratio * Math.PI * 2 + phase * 0.5) *
            envelope *
            pulse *
            reactivity.wobble *
            5;
          const offset =
            Math.sin(ratio * Math.PI * 4 + phase) * envelope * amplitude +
            irregularity;
          let x = left;
          let y = top;

          if (side === 0) {
            x += ratio * (right - left);
            y -= offset;
          } else if (side === 1) {
            x = right + offset;
            y += ratio * (bottom - top);
          } else if (side === 2) {
            x = right - ratio * (right - left);
            y = bottom + offset;
          } else {
            x -= offset;
            y = bottom - ratio * (bottom - top);
          }

          if (side === 0 && point === 0) context.moveTo(x, y);
          else context.lineTo(x, y);
        }
      }
      context.closePath();

      if (band === 0 && pulse > 0.04) {
        context.globalAlpha = Math.min(0.2, alpha * 0.28);
        context.lineWidth = lineWidth * 3.4;
        context.stroke();
      }
      context.globalAlpha = alpha;
      context.lineWidth = lineWidth;
      context.stroke();
    };

    const draw = (time: number) => {
      if (disposed) return;
      const delta = lastTime > 0 ? time - lastTime : 16;
      lastTime = time;
      nativeAudio.readVisualization(raw);
      updateVisualizerReactivity(reactivity, raw, delta);

      context.clearRect(0, 0, width, height);
      context.strokeStyle = accentColor;
      context.lineJoin = 'round';
      context.lineCap = 'round';

      const pulse = Math.min(1, reactivity.pulse);
      const beat = reactivity.beatFlash;

      if (artwork) {
        const rootBounds = root.getBoundingClientRect();
        const artBounds = artwork.getBoundingClientRect();
        const bands = [
          reactivity.bass,
          reactivity.mid,
          reactivity.treble,
        ];
        for (let band = 0; band < bands.length; band += 1) {
          // Keep a faint idle wave even in silence or during quiet passages so
          // the visualizer never appears frozen.
          const level = Math.min(1.2, bands[band]);
          drawArtworkWave(
            artBounds,
            rootBounds,
            band,
            level,
            pulse
          );
        }
      }

      if (controls) {
        const rootBounds = root.getBoundingClientRect();
        const controlBounds = controls.getBoundingClientRect();
        const x = controlBounds.left - rootBounds.left + 8;
        const lineWidth = Math.max(0, controlBounds.width - 16);
        const centerY =
          controlBounds.top - rootBounds.top + controlBounds.height / 2;
        const energies = [
          reactivity.bass,
          reactivity.mid,
          reactivity.treble,
        ];
        for (let band = 0; band < energies.length; band += 1) {
          const level = Math.min(1.2, energies[band]);
          drawWave(
            x,
            centerY + (band - 1) * 12,
            lineWidth,
            2 + level * 18 + pulse * 9 + beat * 2,
            reactivity.phase * (0.8 + band * 0.25) +
              reactivity.wobble * (band - 1) * 0.7,
            0.08 + level * 0.34 + pulse * 0.2,
            band === 0 ? pulse : 0
          );
        }
      }

      context.globalAlpha = 1;
      frameId = window.requestAnimationFrame(draw);
    };

    resize();
    const observer =
      typeof ResizeObserver === 'undefined'
        ? null
        : new ResizeObserver(resize);
    observer?.observe(root);
    window.addEventListener('resize', resize);

    frameId = window.requestAnimationFrame(draw);
    return () => {
      disposed = true;
      window.cancelAnimationFrame(frameId);
      window.clearInterval(visualizationTimer);
      observer?.disconnect();
      window.removeEventListener('resize', resize);
      capture?.stop();
      context.clearRect(0, 0, width, height);
    };
    // `energy` is intentionally consumed through the reactive state object;
    // changing accent repeats the drawing setup without resetting the audio
    // analysis or capture lifecycle.
  }, [accentColor, showToast, trackKey]);

  return (
    <canvas
      ref={canvasRef}
      aria-hidden="true"
      className="pointer-events-none absolute inset-0 z-0 h-full w-full transition-opacity duration-300 opacity-100"
    />
  );
}
