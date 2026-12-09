import test from 'node:test';
import assert from 'node:assert/strict';
import { isLoopbackProxyUrl } from '../src/utils/network.ts';

test('isLoopbackProxyUrl identifies loopback addresses and hosts', () => {
  assert.equal(isLoopbackProxyUrl('http://127.0.0.1:7890'), true);
  assert.equal(isLoopbackProxyUrl('socks5://localhost:1080'), true);
  assert.equal(isLoopbackProxyUrl('http://[::1]:7890'), true);
  assert.equal(isLoopbackProxyUrl('http://0.0.0.0:7890'), true);
  assert.equal(isLoopbackProxyUrl('127.0.0.1:7890'), true);
  assert.equal(isLoopbackProxyUrl('LOCALHOST:8080'), true);
});

test('isLoopbackProxyUrl rejects empty and remote proxy URLs', () => {
  assert.equal(isLoopbackProxyUrl(''), false);
  assert.equal(isLoopbackProxyUrl(null), false);
  assert.equal(isLoopbackProxyUrl(undefined), false);
  assert.equal(isLoopbackProxyUrl('http://192.168.1.10:7890'), false);
  assert.equal(isLoopbackProxyUrl('http://proxy.example.com:8080'), false);
});
