import assert from 'node:assert/strict';
import test from 'node:test';
import {
  findReusableLibraryTrack,
  normalizeMatchText,
  playlistNameFromFile,
} from '../src/lib/csvPlaylistImport.js';

const track = (overrides = {}) => ({
  id: 'library-1',
  title: 'Song A',
  author: 'Artist A',
  duration: 180,
  thumbnail: '',
  url: '/api/media/downloads/a.mp3',
  source: 'youtube',
  ...overrides,
});

test('playlist names come from the CSV filename', () => {
  assert.equal(playlistNameFromFile('My_Spotify-mix.csv'), 'My Spotify mix');
  assert.equal(playlistNameFromFile('.CSV'), 'Imported Playlist');
});

test('match normalization handles Unicode and punctuation', () => {
  assert.equal(normalizeMatchText('  Beyoncé — Halo! '), 'beyonce halo');
  assert.equal(normalizeMatchText('夜に駆ける'), '夜に駆ける');
  assert.equal(normalizeMatchText('夜に駆ける！'), '夜に駆ける');
});

test('reuses a matching library track by id and by title/artist/duration', () => {
  const byId = track({ id: 'abc12345678', title: 'Different title' });
  assert.equal(
    findReusableLibraryTrack([byId], {
      id: 'abc12345678',
      title: 'Song A',
      author: 'Artist A',
      duration: 180,
    })?.id,
    'abc12345678'
  );

  const byMetadata = track();
  assert.equal(
    findReusableLibraryTrack([byMetadata], {
      id: 'another-id',
      title: 'Song A (Remastered)',
      author: 'Artist A',
      duration: 183,
    }),
    null,
    'title differences must not be silently collapsed'
  );
  assert.equal(
    findReusableLibraryTrack([byMetadata], {
      id: 'another-id',
      title: 'Song A',
      author: 'Artist A',
      duration: 182,
    })?.id,
    'library-1'
  );
});

test('never reuses imported metadata placeholders or mismatched durations', () => {
  const imported = track({ source: 'imported', url: 'https://open.spotify.com/track/x' });
  assert.equal(
    findReusableLibraryTrack([imported], {
      id: 'abc12345678',
      title: 'Song A',
      author: 'Artist A',
      duration: 180,
    }),
    null
  );
  const long = track({ duration: 240 });
  assert.equal(
    findReusableLibraryTrack([long], {
      id: 'another',
      title: 'Song A',
      author: 'Artist A',
      duration: 180,
    }),
    null
  );
});
