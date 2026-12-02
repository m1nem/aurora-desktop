'use client';

import { useEffect, useRef } from 'react';
import {
  nativeAudio,
  type AudioVisualizationLevels,
} from '@/lib/nativeAudio';
import { useToastStore } from '@/store/useToastStore';

interface FullModeVisualizerProps {
  active: boolean;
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
  active,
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
    const raw = zeroLevels();
    const smoothed = zeroLevels();
    const artwork = root.querySelector<HTMLElement>('[data-visualization-artwork]');
    const controls = root.querySelector<HTMLElement>('[data-visualization-controls]');
    const capture = active ? nativeAudio.startVisualizationCapture() : null;

    if (active && capture && !capture.supported) {
      showToast(
        'Audio visualization is unavailable for this browser audio source.'
      );
    }

    const resize = () => {
      const bounds = root.getBoundingClientRect();
      const pixelRatio = Math.min(window.devicePixelRatio || 1, 2);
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
      alpha: number
    ) => {
      if (alpha <= 0.005 || lineWidth <= 0) return;
      context.globalAlpha = Math.min(alpha, 0.58);
      context.lineWidth = 1.5;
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
      energy: number,
      time: number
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
      const padding = Math.min(availablePadding, 3 + band * 4.5);
      const left = bounds.left - rootBounds.left - padding;
      const right = bounds.right - rootBounds.left + padding;
      const top = bounds.top - rootBounds.top - padding;
      const bottom = bounds.bottom - rootBounds.top + padding;
      const amplitude = 2 + energy * 9;
      const phase = time * 0.001 * (band + 1);

      context.globalAlpha = 0.22 + energy * 0.45;
      context.lineWidth = 1.5 + energy * 1.25;
      context.beginPath();

      for (let side = 0; side < 4; side += 1) {
        for (let point = side === 0 ? 0 : 1; point <= 32; point += 1) {
          const ratio = point / 32;
          const envelope = Math.sin(Math.PI * ratio) ** 2;
          const offset =
            Math.sin(ratio * Math.PI * 4 + phase) * envelope * amplitude;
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
      context.stroke();
    };

    const draw = (time: number) => {
      if (disposed || !active) return;
      nativeAudio.readVisualization(raw);
      smoothed.bass += (raw.bass - smoothed.bass) * (raw.bass > smoothed.bass ? 0.2 : 0.09);
      smoothed.mid += (raw.mid - smoothed.mid) * (raw.mid > smoothed.mid ? 0.2 : 0.09);
      smoothed.treble += (raw.treble - smoothed.treble) * (raw.treble > smoothed.treble ? 0.2 : 0.09);
      smoothed.rms += (raw.rms - smoothed.rms) * (raw.rms > smoothed.rms ? 0.2 : 0.09);

      context.clearRect(0, 0, width, height);
      context.strokeStyle = accentColor;

      if (artwork) {
        const rootBounds = root.getBoundingClientRect();
        const artBounds = artwork.getBoundingClientRect();
        const bands = [smoothed.bass, smoothed.mid, smoothed.treble];
        for (let band = 0; band < bands.length; band += 1) {
          const energy = Math.min(1, Math.sqrt(Math.max(0, bands[band])) * 2.8);
          if (energy < 0.08) continue;
          drawArtworkWave(artBounds, rootBounds, band, energy, time);
        }
      }

      if (controls) {
        const rootBounds = root.getBoundingClientRect();
        const controlBounds = controls.getBoundingClientRect();
        const x = controlBounds.left - rootBounds.left + 8;
        const lineWidth = Math.max(0, controlBounds.width - 16);
        const centerY =
          controlBounds.top - rootBounds.top + controlBounds.height / 2;
        const energies = [smoothed.bass, smoothed.mid, smoothed.treble];
        for (let band = 0; band < energies.length; band += 1) {
          const energy = Math.min(
            1,
            Math.sqrt(Math.max(0, energies[band])) * 2.8
          );
          drawWave(
            x,
            centerY + (band - 1) * 12,
            lineWidth,
            3 + energy * 24,
            time * 0.001 * (band + 1),
            0.12 + energy * 0.42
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

    if (active) frameId = window.requestAnimationFrame(draw);
    return () => {
      disposed = true;
      window.cancelAnimationFrame(frameId);
      observer?.disconnect();
      window.removeEventListener('resize', resize);
      capture?.stop();
      if (trackKey) {
        context.clearRect(0, 0, width, height);
      }
    };
  }, [active, accentColor, showToast, trackKey]);

  return (
    <canvas
      ref={canvasRef}
      aria-hidden="true"
      className={`pointer-events-none absolute inset-0 z-0 h-full w-full transition-opacity duration-300 ${
        active ? 'opacity-100' : 'opacity-0'
      }`}
    />
  );
}
