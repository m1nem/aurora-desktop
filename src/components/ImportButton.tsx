// AURORA_PATCH: ImportButton v2 - Cloud Upload for Listen Along
'use client';

import { apiFetch } from '@/lib/api';
import { useEffect, useRef, useState } from 'react';
import { Button } from './ui/Button';
import { readAudioDuration } from '@/lib/audioDuration';
import { usePlayerStore } from '@/store/usePlayerStore';
import { useSettingsStore } from '@/store/useSettingsStore';
import type { Track } from '@/types';

interface ImportButtonProps {
  onImported?: () => void;
}

interface UploadResult {
  url: string;
  track?: Track;
}

export function ImportButton({ onImported }: ImportButtonProps) {
  const fileInput = useRef<HTMLInputElement>(null);
  const folderInput = useRef<HTMLInputElement>(null);
  const statusTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const addTracks = usePlayerStore((s) => s.addTracks);
  const [uploadStatus, setUploadStatus] = useState<string | null>(null);
  const uiMode = useSettingsStore((s) => s.uiMode);
  const glass = uiMode === 'glass';

  useEffect(
    () => () => {
      if (statusTimer.current) clearTimeout(statusTimer.current);
    },
    []
  );

  const uploadFile = async (file: File): Promise<UploadResult | null> => {
    try {
      const formData = new FormData();
      formData.append('file', file);

      const res = await apiFetch('/api/upload', {
        method: 'POST',
        body: formData,
      });

      if (!res.ok) return null;
      const data = await res.json();
      if (!data.url) return null;
      return { url: data.url as string, track: data.track as Track | undefined };
    } catch {
      return null;
    }
  };

  const handleFiles = async (files: FileList | null) => {
    if (!files || files.length === 0) return;

    const audioExtensions = [
      '.mp3',
      '.wav',
      '.ogg',
      '.oga',
      '.m4a',
      '.aac',
      '.flac',
      '.opus',
      '.webm',
    ];
    const audioFiles = Array.from(files).filter(
      (file) =>
        file.type.startsWith('audio/') ||
        audioExtensions.some((extension) =>
          file.name.toLowerCase().endsWith(extension)
        )
    );

    if (audioFiles.length === 0) return;

    setUploadStatus(`Uploading 0/${audioFiles.length}...`);

    const newTracks: Track[] = [];

    for (let i = 0; i < audioFiles.length; i++) {
      const file = audioFiles[i];
      setUploadStatus(`Uploading ${i + 1}/${audioFiles.length}...`);

      const baseName = file.name.replace(/\.[^.]+$/, '');
      const localPreviewUrl = URL.createObjectURL(file);

      // Copy the file into the local media root so playback survives reloads.
      const uploaded = await uploadFile(file);

      if (uploaded?.track) {
        URL.revokeObjectURL(localPreviewUrl);
        newTracks.push(uploaded.track);
      } else {
        const localDuration = await readAudioDuration(localPreviewUrl);
        newTracks.push({
          id: `track-${file.name}-${file.size}-${Date.now()}-${i}`,
          title: baseName,
          author: 'Local audio',
          duration: localDuration ? Math.round(localDuration) : 0,
          thumbnail: '',
          url: localPreviewUrl,
          source: 'local',
          fileSize: file.size,
          uploadedAt: Date.now(),
        });
      }
    }

    if (newTracks.length > 0) {
      addTracks(newTracks);
      onImported?.();
    }

    setUploadStatus('Uploaded!');
    if (statusTimer.current) clearTimeout(statusTimer.current);
    statusTimer.current = setTimeout(() => {
      statusTimer.current = null;
      setUploadStatus(null);
    }, 2000);
  };

  return (
    <div className="inline-flex items-center gap-2">
      <Button
        variant={glass ? 'subtle' : 'primary'}
        size="md"
        onClick={() => fileInput.current?.click()}
        disabled={!!uploadStatus && uploadStatus.startsWith('Uploading')}
        className={glass ? 'glass-pill-btn !border-[var(--glass-border-strong)] !bg-[var(--glass-row)] !text-[var(--glass-text)]' : undefined}
      >
        {glass
          ? (uploadStatus ?? 'Import MP3')
          : uploadStatus
            ? `[ ${uploadStatus} ]`
            : '[ + Import MP3 ]'}
      </Button>

      <Button
        variant="subtle"
        size="md"
        onClick={() => folderInput.current?.click()}
        title="Import directory of audio files"
        disabled={!!uploadStatus && uploadStatus.startsWith('Uploading')}
        className={glass ? 'glass-pill-btn !border-[var(--glass-border)] !bg-[var(--glass-row)] !text-[var(--glass-text)]' : undefined}
      >
        {glass ? 'Import Folder' : '[ + Folder ]'}
      </Button>

      <input
        ref={fileInput}
        type="file"
        accept="audio/*,.mp3,.wav,.ogg,.oga,.flac,.m4a,.aac,.opus,.webm"
        multiple
        className="hidden"
        onChange={(e) => {
          handleFiles(e.target.files);
          e.target.value = '';
        }}
      />

      <input
        ref={folderInput}
        type="file"
        multiple
        {...({ webkitdirectory: 'true', directory: '' } as Record<string, string>)}
        className="hidden"
        onChange={(e) => {
          handleFiles(e.target.files);
          e.target.value = '';
        }}
      />
    </div>
  );
}
