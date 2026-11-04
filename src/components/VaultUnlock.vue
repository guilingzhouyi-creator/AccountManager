<template>
  <div class="unlock-container">
    <div class="unlock-card">
      <div class="brand-header">
        <div class="logo-badge">
          <svg width="32" height="32" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <rect x="3" y="11" width="18" height="11" rx="2" ry="2"></rect>
            <path d="M7 11V7a5 5 0 0 1 10 0v4"></path>
          </svg>
        </div>
        <div class="brand-title-wrap">
          <h1>Google 账号管理保险箱</h1>
          <span
            v-if="appVersion"
            class="app-version-pill"
            :title="`版本号: ${appVersion.formatted_version}\n构建时间: ${appVersion.build_time}\nGit 提交: ${appVersion.git_hash}`"
          >
            {{ appVersion.formatted_version }}
          </span>
        </div>
        <p class="subtitle">单文件本地离线加密存储 · 零网络外联 · 2FA 实时算法</p>
      </div>

      <!-- Agy Studio OAuth 挂起提示条 -->
      <div v-if="hasPendingOAuth" class="oauth-pending-banner">
        <span class="pulse-icon">⚡</span>
        <div>
          <div class="banner-title">检测到 Agy Studio 发起的 OAuth 认证请求</div>
          <div class="banner-desc">请输入主密码解锁保险箱，系统将自动进入账号选择与指纹沙箱授权流程</div>
        </div>
      </div>

      <!-- 模式切换：解锁现有文件 / 新建加密保险箱 -->
      <div class="mode-tabs">
        <button
          type="button"
          :class="['tab-btn', mode === 'unlock' ? 'active' : '']"
          @click="switchMode('unlock')"
        >
          📂 解锁现有保险箱
        </button>
        <button
          type="button"
          :class="['tab-btn', mode === 'create' ? 'active' : '']"
          @click="switchMode('create')"
        >
          ✨ 新建加密保险箱
        </button>
      </div>

      <form @submit.prevent="handleSubmit" novalidate class="form-body">
        <!-- 解锁模式：多密码箱快捷发现与切换中心 -->
        <div v-if="mode === 'unlock'" class="vault-switcher-block">
          <div class="section-label-row">
            <label class="section-title">
              🗄️ 切换登录密码箱
              <span class="vault-count-badge" v-if="allAvailableVaults.length > 0">
                ({{ allAvailableVaults.length }} 个可用)
              </span>
            </label>
            <button
              type="button"
              class="btn-rescan-vaults"
              @click="refreshDiscoveredVaults"
              :disabled="isScanningVaults"
              title="重新扫描用户数据目录中的所有密码箱"
            >
              <span :class="{ 'spin-icon': isScanningVaults }">🔄</span>
              <span>{{ isScanningVaults ? '扫描中...' : '重新扫描' }}</span>
            </button>
          </div>

          <!-- 已发现的密码箱卡片切换列表 -->
          <div v-if="allAvailableVaults.length > 0" class="discovered-vault-list">
            <div
              v-for="v in allAvailableVaults"
              :key="v.absolute_path"
              class="discovered-vault-item"
              :class="{ active: isCurrentPath(v.absolute_path) }"
              @click="selectVault(v.absolute_path)"
              :title="'点击切换至此密码箱: ' + v.absolute_path"
            >
              <div class="vault-item-left">
                <span class="vault-item-icon">{{ isCurrentPath(v.absolute_path) ? '🔓' : '🔒' }}</span>
                <div class="vault-item-details">
                  <div class="vault-item-name-row">
                    <span class="vault-item-name">{{ v.file_name }}</span>
                    <span v-if="isCurrentPath(v.absolute_path)" class="vault-item-badge">当前已选</span>
                  </div>
                  <div class="vault-item-meta">
                    <span class="vault-item-size">{{ v.formatted_size }}</span>
                    <span class="vault-item-sep" v-if="v.modified_at">·</span>
                    <span class="vault-item-time" v-if="v.modified_at">{{ v.modified_at }}</span>
                  </div>
                </div>
              </div>
              <div class="vault-item-right">
                <span v-if="isCurrentPath(v.absolute_path)" class="vault-item-check">✓</span>
                <span v-else class="vault-item-switch-btn">切换 ➜</span>
              </div>
            </div>
          </div>
        </div>

        <!-- 保险箱持久化文件路径管理区 -->
        <div class="form-group">
          <div class="section-label-row">
            <label class="section-title">
              {{ mode === 'unlock' ? '当前保险箱存储路径' : '新保险箱保存路径' }}
            </label>
            <span class="section-badge" v-if="isDefaultPath">默认用户目录</span>
          </div>

          <!-- 路径展示与原生操作按钮栏 (只读地址栏，禁止直接手动键入篡改) -->
          <div class="path-action-row">
            <div
              class="path-input-wrapper"
              :title="mode === 'unlock' ? '当前选定的保险箱文件路径（只读模式，请点击上方密码箱列表切换或点击右侧「系统浏览」）' : '新保险箱保存路径（只读模式，请点击右侧「另存位置」）'"
              @click="handleNativeBrowse"
            >
              <span class="input-icon">🔒</span>
              <input
                type="text"
                :value="vaultPath"
                readonly
                tabindex="-1"
                class="vault-path-input mono readonly-address-bar"
                :placeholder="mode === 'unlock' ? '请选择上方密码箱或点击右侧「系统浏览」...' : '请点击右侧「另存位置」选择新保存路径...'"
              />
              <span class="readonly-badge">只读</span>
            </div>
            <button
              type="button"
              class="btn-os-dialog"
              @click="handleNativeBrowse"
              :title="mode === 'unlock' ? '调用系统文件管理器选择已有 .vault 文件' : '调用系统文件管理器选择新文件保存位置'"
            >
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"></path>
              </svg>
              <span>{{ mode === 'unlock' ? '系统浏览' : '另存位置' }}</span>
            </button>
          </div>

          <!-- 辅助快捷工具按钮组 -->
          <div class="path-tools-bar">
            <button
              type="button"
              class="tool-btn"
              @click="useDefaultPath"
              title="切换为系统默认用户数据目录 (~/.google_account_manager/accounts.vault)"
            >
              <span>🏠 恢复默认</span>
            </button>
            <button
              type="button"
              class="tool-btn"
              @click="handleRevealExplorer"
              :disabled="!metadata"
              title="在 Windows 资源管理器中高亮定位当前保险箱文件"
            >
              <span>🔍 所在文件夹</span>
            </button>
          </div>

          <!-- 实时文件状态诊断卡片 (消除脆弱字符串的不确定性) -->
          <div v-if="metadata" class="vault-metadata-card" :class="metaStatusClass">
            <div class="meta-header-row">
              <div class="meta-title-group">
                <span class="meta-icon">{{ metaStatusIcon }}</span>
                <span class="meta-filename" :title="metadata.absolute_path">{{ metadata.file_name }}</span>
                <span v-if="metadata.exists" class="meta-size-tag">{{ metadata.formatted_size }}</span>
              </div>
              <span class="meta-state-tag" :class="metaStatusClass">
                {{ metaStatusText }}
              </span>
            </div>

            <div class="meta-dir-row mono" :title="metadata.absolute_path">
              <span class="meta-dir-label">存储路径:</span>
              <span class="meta-dir-text">{{ metadata.absolute_path }}</span>
            </div>

            <div v-if="metadata.modified_at" class="meta-hint-row">
              <span class="meta-hint-text">最近同步修改: {{ metadata.modified_at }}</span>
            </div>

            <div v-if="metaWarningHint" class="meta-warning-row">
              <span>{{ metaWarningHint }}</span>
            </div>
          </div>
        </div>

        <!-- 主密码输入区域 -->
        <div class="form-group">
          <label class="section-title">主密码 (Master Password)</label>
          <div class="password-wrapper">
            <input
              ref="passwordInputRef"
              :type="showPassword ? 'text' : 'password'"
              v-model="password"
              placeholder="请输入加密保险箱主密码"
            />
            <button type="button" class="toggle-eye" @click="showPassword = !showPassword">
              {{ showPassword ? '隐藏' : '显示' }}
            </button>
          </div>
        </div>

        <!-- 新建模式下的确认密码 -->
        <div v-if="mode === 'create'" class="form-group">
          <label class="section-title">确认主密码</label>
          <div class="password-wrapper">
            <input
              :type="showPassword ? 'text' : 'password'"
              v-model="confirmPassword"
              placeholder="请再次确认输入主密码"
            />
          </div>
        </div>

        <div v-if="errorMessage" class="error-box">
          {{ errorMessage }}
        </div>

        <button type="submit" class="btn-primary submit-btn" :disabled="loading">
          {{ loading ? '处理中...' : (mode === 'unlock' ? '安全解锁保险箱' : '创建并初始化保险箱') }}
        </button>
      </form>

      <div class="security-notice">
        <div class="notice-title">🛡️ 架构安全保障</div>
        <p>本系统采用 <strong>Argon2id</strong> 强抗暴力破解派生密钥与 <strong>AES-256-GCM</strong> 认证加密。主密码绝不以明文或哈希落盘，一旦遗忘将无法找回数据，请妥善保管。</p>
      </div>

      <div class="unlock-footer-links">
        <button type="button" class="btn-text-link" @click="emit('open-logs')">
          📋 查看系统运行日志 (排障与自检)
        </button>
        <span
          v-if="appVersion"
          class="footer-version-tag"
          :title="`版本号: ${appVersion.formatted_version}\n构建时间: ${appVersion.build_time}\nGit 提交: ${appVersion.git_hash}`"
        >
          {{ appVersion.formatted_version }}
        </span>
      </div>
    </div>

    <!-- 新建保险箱安全警告确认浮窗 (使用 Teleport 直挂全局 Body，杜绝层级与溢出遮挡) -->
    <Teleport to="body">
      <transition name="warning-modal-fade">
        <div
          v-if="showCreateWarningModal"
          class="warning-modal-backdrop"
          @click.self="showCreateWarningModal = false"
        >
          <div class="warning-modal-card" role="dialog" aria-modal="true">
            <div class="warning-card-header">
              <div class="warning-badge-icon">⚠️</div>
              <div class="warning-header-text">
                <h3>安全创建确认：请牢记主密码</h3>
                <p>零网络外联 · 本地高抗暴力 Argon2id 离线加密</p>
              </div>
              <button
                type="button"
                class="warning-close-btn"
                @click="showCreateWarningModal = false"
                title="关闭并返回修改"
              >
                ×
              </button>
            </div>

            <div class="warning-card-body">
              <!-- 核心警示红框 (严格遵循要求包含核心文案) -->
              <div class="critical-warning-box">
                <div class="critical-warning-title">
                  ⚠️ 忘记密码将导致保险箱无法打开，请牢记或妥善保管！
                </div>
                <p class="critical-warning-desc">
                  本系统为 100% 本地离线高强认证加密，绝不向任何云端上传密码或哈希，无任何后门与找回机制。若遗失密码，所有数据将永久损毁且无法找回。
                </p>
              </div>

              <!-- 目标已存在覆盖提示 (如有) -->
              <div v-if="metadata && metadata.exists" class="overwrite-warning-box">
                ⚠️ 警示：目标文件「{{ metadata.file_name }}」已存在！继续确认创建将完全覆盖并重置原有保险箱数据！
              </div>

              <!-- 参数核对 -->
              <div class="warning-param-list">
                <div class="param-row">
                  <span class="param-label">保存目标路径:</span>
                  <span class="param-value mono" :title="vaultPath.trim()">{{ vaultPath.trim() }}</span>
                </div>
                <div class="param-row">
                  <span class="param-label">设定主密码:</span>
                  <div class="param-password-group">
                    <span class="param-password mono">
                      {{ showModalPassword ? password : '●'.repeat(Math.min(password.length, 16)) }}
                    </span>
                    <button
                      type="button"
                      class="btn-toggle-modal-pwd"
                      @click="showModalPassword = !showModalPassword"
                    >
                      {{ showModalPassword ? '隐藏明文' : '查看明文核对' }}
                    </button>
                  </div>
                </div>
                <div class="param-tip">
                  💡 提示：请核对字符及大小写，并建议将密码备份于离线安全介质中。
                </div>
              </div>

              <!-- 强制确认勾选 -->
              <div class="acknowledge-row">
                <label class="checkbox-label">
                  <input type="checkbox" v-model="hasAcknowledgedRisk" />
                  <span>我已知晓忘记密码将导致保险箱无法找回，已妥善记录/牢记此密码</span>
                </label>
              </div>
            </div>

            <div class="warning-card-footer">
              <button
                type="button"
                class="btn-secondary"
                @click="showCreateWarningModal = false"
              >
                返回修改
              </button>
              <button
                type="button"
                class="btn-danger-confirm"
                :disabled="!hasAcknowledgedRisk || loading"
                @click="executeCreateVault"
              >
                {{ loading ? '正在初始化加密保险箱...' : '我已牢记，确认创建' }}
              </button>
            </div>
          </div>
        </div>
      </transition>
    </Teleport>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted } from 'vue';
import { api } from '../api';
import type { VaultFileMetadata, AppVersionInfo } from '../types';
import {
  normalizePath,
  arePathsEqual,
  getFileName,
  sortVaultMetadata,
} from '../utils/path';

defineProps<{
  hasPendingOAuth?: boolean;
}>();

const emit = defineEmits(['unlocked', 'open-logs']);

const appVersion = ref<AppVersionInfo | null>(null);
const mode = ref<'unlock' | 'create'>('unlock');
const vaultPath = ref('');
const password = ref('');
const confirmPassword = ref('');
const showPassword = ref(false);
const loading = ref(false);
const errorMessage = ref('');

const metadata = ref<VaultFileMetadata | null>(null);
const defaultVaultPath = ref('');
const recentPaths = ref<string[]>([]);
const discoveredVaults = ref<VaultFileMetadata[]>([]);
const isScanningVaults = ref(false);

// 新建密码箱安全警示浮窗
const showCreateWarningModal = ref(false);
const hasAcknowledgedRisk = ref(false);
const showModalPassword = ref(false);
const passwordInputRef = ref<HTMLInputElement | null>(null);

onMounted(async () => {
  // 0. 读取版本管理内核元数据
  try {
    appVersion.value = await api.getAppVersionInfo();
  } catch (e) {
    console.warn('Failed to load version info', e);
  }

  // 1. 获取系统默认持久化路径
  try {
    const def = await api.getDefaultVaultPath();
    if (def) defaultVaultPath.value = def;
  } catch (e) {
    console.warn('Failed to get default vault path', e);
  }

  // 2. 读取最近使用历史
  try {
    const savedRecents = localStorage.getItem('recent_vault_paths');
    if (savedRecents) {
      const parsed = JSON.parse(savedRecents);
      if (Array.isArray(parsed)) {
        recentPaths.value = parsed.filter((p) => typeof p === 'string' && p.trim().length > 0);
      }
    }
  } catch {}

  // 3. 读取上次选中的路径
  const saved = localStorage.getItem('last_vault_path');
  if (saved && saved.trim()) {
    vaultPath.value = saved.trim();
  } else if (defaultVaultPath.value) {
    vaultPath.value = defaultVaultPath.value;
  } else {
    vaultPath.value = 'accounts.vault';
  }

  // 4. 自动扫描所有可用密码箱
  await refreshDiscoveredVaults();

  // 5. 初始化获取路径元数据
  await updateMetadata();

  // 6. 如果当前选定路径不存在，而本地有已发现的有效密码箱，自动选择第一个有效密码箱
  if ((!metadata.value || !metadata.value.exists) && discoveredVaults.value.length > 0) {
    const validVault = discoveredVaults.value.find((v) => v.exists) || discoveredVaults.value[0];
    vaultPath.value = validVault.absolute_path;
    await updateMetadata();
  }
});

// 扫描所有发现的密码箱
async function refreshDiscoveredVaults() {
  isScanningVaults.value = true;
  try {
    const files = await api.listDiscoveredVaultFiles();
    discoveredVaults.value = files;
  } catch (err) {
    console.warn('Failed to scan discovered vaults', err);
  } finally {
    isScanningVaults.value = false;
  }
}

// 汇总所有可切换的密码箱（合并用户目录扫描项 + 本地历史项 + 当前选定文件），并执行多维确定性排序
const allAvailableVaults = computed<VaultFileMetadata[]>(() => {
  const map = new Map<string, VaultFileMetadata>();

  // 1. 已扫描到的文件
  for (const v of discoveredVaults.value) {
    const key = normalizePath(v.absolute_path).toLowerCase();
    map.set(key, v);
  }

  // 2. 本地历史最近使用过的保险箱 (若尚未在列表中则智能补全)
  for (const p of recentPaths.value) {
    if (!p) continue;
    const key = normalizePath(p).toLowerCase();
    if (!map.has(key)) {
      const fn = getFileName(p);
      map.set(key, {
        raw_path: p,
        file_name: fn,
        absolute_path: p,
        parent_dir: '',
        exists: true,
        is_file: true,
        size_bytes: 0,
        formatted_size: '历史',
        modified_at: null,
        is_valid_vault: true,
        is_dir_writable: true,
      });
    }
  }

  // 3. 当前选中的元数据（如果存在且有效）
  if (metadata.value && metadata.value.exists) {
    const key = normalizePath(metadata.value.absolute_path).toLowerCase();
    map.set(key, metadata.value);
  }

  // 4. 如果列表中尚无数据，但有默认路径，构造成一条
  if (map.size === 0 && defaultVaultPath.value) {
    const fn = getFileName(defaultVaultPath.value);
    const key = normalizePath(defaultVaultPath.value).toLowerCase();
    map.set(key, {
      raw_path: defaultVaultPath.value,
      file_name: fn,
      absolute_path: defaultVaultPath.value,
      parent_dir: '',
      exists: false,
      is_file: true,
      size_bytes: 0,
      formatted_size: '0 B',
      modified_at: null,
      is_valid_vault: false,
      is_dir_writable: true,
    });
  }

  // 多维度确定性排序：当前选定 > 存在性 > 修改时间倒序 > 自然文件名
  return sortVaultMetadata(Array.from(map.values()), vaultPath.value);
});

const isDefaultPath = computed(() => {
  if (!vaultPath.value || !defaultVaultPath.value) return false;
  return arePathsEqual(vaultPath.value, defaultVaultPath.value);
});

function isCurrentPath(p: string): boolean {
  if (!vaultPath.value) return false;
  return arePathsEqual(p, vaultPath.value);
}

// 用户在多密码箱切换栏中点击某个密码箱
function selectVault(absPath: string) {
  if (isCurrentPath(absPath)) return;
  vaultPath.value = absPath;
  password.value = '';
  errorMessage.value = '';
  updateMetadata();
  saveRecentPath(absPath);
  passwordInputRef.value?.focus();
}

async function updateMetadata() {
  const current = vaultPath.value.trim();
  if (!current) {
    metadata.value = null;
    return;
  }
  try {
    const meta = await api.getVaultMetadata(current);
    metadata.value = meta;
  } catch (e) {
    console.warn('Metadata query failed', e);
  }
}

// 调用操作系统级原生文件选择器 (Open Dialog / Save Dialog)
async function handleNativeBrowse() {
  errorMessage.value = '';
  try {
    const initialDir = metadata.value?.parent_dir || undefined;
    if (mode.value === 'unlock') {
      const selected = await api.pickVaultFile(initialDir);
      if (selected) {
        vaultPath.value = selected;
        password.value = '';
        await updateMetadata();
        saveRecentPath(selected);
        await refreshDiscoveredVaults();
        passwordInputRef.value?.focus();
      }
    } else {
      const defaultName = metadata.value?.file_name || 'accounts.vault';
      const selected = await api.saveVaultFile(defaultName, initialDir);
      if (selected) {
        vaultPath.value = selected;
        await updateMetadata();
        saveRecentPath(selected);
      }
    }
  } catch (err) {
    console.error('Native dialog error', err);
    errorMessage.value = `调起系统文件对话框失败: ${err instanceof Error ? err.message : String(err)}`;
  }
}

// 恢复默认用户目录
async function useDefaultPath() {
  errorMessage.value = '';
  if (defaultVaultPath.value) {
    vaultPath.value = defaultVaultPath.value;
  } else {
    try {
      const def = await api.getDefaultVaultPath();
      vaultPath.value = def || 'accounts.vault';
      defaultVaultPath.value = vaultPath.value;
    } catch {
      vaultPath.value = 'accounts.vault';
    }
  }
  await updateMetadata();
  saveRecentPath(vaultPath.value);
  await refreshDiscoveredVaults();
}

// 在系统资源管理器中定位
async function handleRevealExplorer() {
  if (!vaultPath.value.trim()) return;
  try {
    await api.revealVaultInExplorer(vaultPath.value.trim());
  } catch (err) {
    errorMessage.value = `打开系统文件夹失败: ${err instanceof Error ? err.message : String(err)}`;
  }
}

function switchMode(newMode: 'unlock' | 'create') {
  mode.value = newMode;
  errorMessage.value = '';
  password.value = '';
  confirmPassword.value = '';

  if (newMode === 'create') {
    // 新建模式：如果当前选中的路径已经存在文件，自动生成一个未占用的新路径建议
    if (!vaultPath.value || (metadata.value && metadata.value.exists)) {
      const baseDir = metadata.value?.parent_dir || defaultVaultPath.value.replace(/[/\\][^/\\]+$/, '');
      const d = new Date();
      const dateTag = `${d.getFullYear()}${String(d.getMonth() + 1).padStart(2, '0')}${String(d.getDate()).padStart(2, '0')}`;
      let candidate = baseDir ? `${baseDir}\\accounts_${dateTag}.vault` : `accounts_${dateTag}.vault`;
      let counter = 1;
      while (discoveredVaults.value.some((v) => v.absolute_path.toLowerCase() === candidate.toLowerCase())) {
        candidate = baseDir ? `${baseDir}\\accounts_${dateTag}_${counter}.vault` : `accounts_${dateTag}_${counter}.vault`;
        counter++;
      }
      vaultPath.value = candidate;
      updateMetadata();
    }
  } else {
    // 解锁模式：如果当前路径不存在，自动回退到第一个存在的密码箱
    if ((!metadata.value || !metadata.value.exists) && discoveredVaults.value.length > 0) {
      const validVault = discoveredVaults.value.find((v) => v.exists) || discoveredVaults.value[0];
      vaultPath.value = validVault.absolute_path;
      updateMetadata();
    }
  }
}

function saveRecentPath(pathStr: string) {
  const trimmed = pathStr.trim();
  if (!trimmed) return;
  const list = [trimmed, ...recentPaths.value.filter((p) => p.toLowerCase() !== trimmed.toLowerCase())];
  recentPaths.value = list.slice(0, 8);
  try {
    localStorage.setItem('recent_vault_paths', JSON.stringify(recentPaths.value));
    localStorage.setItem('last_vault_path', trimmed);
  } catch {}
}

const metaStatusClass = computed(() => {
  if (!metadata.value) return 'status-neutral';
  if (mode.value === 'unlock') {
    if (metadata.value.exists) {
      return metadata.value.is_valid_vault ? 'status-success' : 'status-warning';
    }
    return 'status-danger';
  } else {
    // create mode
    if (metadata.value.exists) {
      return 'status-warning';
    }
    return metadata.value.is_dir_writable ? 'status-success' : 'status-danger';
  }
});

const metaStatusIcon = computed(() => {
  if (!metadata.value) return '📄';
  if (mode.value === 'unlock') {
    if (metadata.value.exists) {
      return metadata.value.is_valid_vault ? '🔒' : '⚠️';
    }
    return '❌';
  } else {
    if (metadata.value.exists) return '⚠️';
    return metadata.value.is_dir_writable ? '✨' : '❌';
  }
});

const metaStatusText = computed(() => {
  if (!metadata.value) return '';
  if (mode.value === 'unlock') {
    if (metadata.value.exists) {
      return metadata.value.is_valid_vault ? '加密文件就绪' : '未知格式文件';
    }
    return '文件不存在';
  } else {
    if (metadata.value.exists) return '文件将覆盖';
    return metadata.value.is_dir_writable ? '新建位置就绪' : '目录不可写';
  }
});

const metaWarningHint = computed(() => {
  if (!metadata.value) return null;
  if (mode.value === 'unlock' && !metadata.value.exists) {
    return '注意：目标路径下无此文件，无法解锁。请点击上方「系统浏览」选取已有文件，或切换至「新建」模式。';
  }
  if (mode.value === 'create' && metadata.value.exists) {
    return '注意：目标位置已存在同名文件，继续创建将覆盖重置此保险箱数据！';
  }
  if (mode.value === 'create' && !metadata.value.is_dir_writable) {
    return '注意：该目录没有写入权限或路径格式非法，请选择其他文件夹。';
  }
  return null;
});

// 表单提交响应：全面自测校验并在新建模式下弹出专属警告浮窗
const handleSubmit = async () => {
  errorMessage.value = '';
  const cleanPath = vaultPath.value.trim();
  if (!cleanPath) {
    errorMessage.value = '请输入有效的保险箱文件路径';
    return;
  }

  // 解锁模式检查目标文件是否存在
  if (mode.value === 'unlock') {
    if (metadata.value && !metadata.value.exists) {
      errorMessage.value = '目标保险箱文件不存在，请点击「系统浏览」选择已有文件或切换到「新建」模式';
      return;
    }
  }

  // 密码输入检查
  if (!password.value) {
    errorMessage.value = '请输入主密码';
    passwordInputRef.value?.focus();
    return;
  }

  // 新建模式参数检查
  if (mode.value === 'create') {
    if (!confirmPassword.value) {
      errorMessage.value = '请在「确认主密码」输入框中再次输入密码以完成核对';
      return;
    }
    if (password.value !== confirmPassword.value) {
      errorMessage.value = '两次输入的主密码不一致，请仔细核对后重新输入';
      return;
    }
    if (password.value.length < 6) {
      errorMessage.value = '主密码长度建议至少 6 位以上以保障数据安全性';
      return;
    }
    if (metadata.value && !metadata.value.is_dir_writable) {
      errorMessage.value = '目标目录没有写入权限或路径格式非法，请选择其他文件夹';
      return;
    }

    // 拦截创建并弹出专属确认浮窗！
    hasAcknowledgedRisk.value = false;
    showModalPassword.value = false;
    showCreateWarningModal.value = true;
    return;
  }

  // 解锁模式直接执行
  loading.value = true;
  try {
    const status = await api.unlockVault(cleanPath, password.value);
    saveRecentPath(cleanPath);
    emit('unlocked', status);
  } catch (err) {
    errorMessage.value = err instanceof Error ? err.message : String(err);
  } finally {
    loading.value = false;
  }
};

// 在警示浮窗确认后真正执行新建
async function executeCreateVault() {
  if (!hasAcknowledgedRisk.value) return;
  const cleanPath = vaultPath.value.trim();
  loading.value = true;
  try {
    const status = await api.createVault(cleanPath, password.value);
    saveRecentPath(cleanPath);
    showCreateWarningModal.value = false;
    emit('unlocked', status);
  } catch (err) {
    showCreateWarningModal.value = false;
    errorMessage.value = err instanceof Error ? err.message : String(err);
  } finally {
    loading.value = false;
  }
}
</script>

<style scoped>
.unlock-container {
  display: flex;
  justify-content: center;
  align-items: center;
  align-items: safe center;
  min-height: 100vh;
  width: 100%;
  overflow-y: auto;
  overflow-x: hidden;
  box-sizing: border-box;
  padding: 24px 16px;
}

.unlock-card {
  margin: 0 auto;
  background-color: var(--bg-secondary);
  border: 1px solid var(--border-color);
  border-radius: 16px;
  width: 100%;
  max-width: 530px;
  padding: 26px 28px;
  box-shadow: 0 24px 48px rgba(0, 0, 0, 0.5);
  box-sizing: border-box;
  flex-shrink: 0;
}

.brand-header {
  text-align: center;
  margin-bottom: 16px;
}

.logo-badge {
  display: inline-flex;
  padding: 10px;
  background: rgba(56, 189, 248, 0.1);
  color: var(--accent);
  border-radius: 12px;
  margin-bottom: 8px;
}

.brand-header h1 {
  font-size: 20px;
  font-weight: 700;
  color: var(--text-main);
  margin: 0;
  white-space: nowrap;
}

.subtitle {
  font-size: 12.5px;
  color: var(--text-muted);
  margin-top: 4px;
}

.mode-tabs {
  display: flex;
  background-color: var(--bg-input);
  border-radius: 8px;
  padding: 4px;
  margin-bottom: 14px;
  border: 1px solid rgba(51, 65, 85, 0.4);
}

.tab-btn {
  flex: 1;
  padding: 8px 12px;
  border-radius: 6px;
  font-size: 13px;
  font-weight: 600;
  color: var(--text-muted);
  background: transparent;
  border: none;
  cursor: pointer;
  transition: all 0.15s ease;
}

.tab-btn.active {
  background-color: var(--bg-hover);
  color: var(--text-main);
  box-shadow: 0 2px 6px rgba(0, 0, 0, 0.25);
}

.form-body {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

/* 密码箱快捷发现与切换中心 */
.vault-switcher-block {
  background: rgba(15, 23, 42, 0.5);
  border: 1px solid rgba(51, 65, 85, 0.6);
  border-radius: 10px;
  padding: 12px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.btn-rescan-vaults {
  background: transparent;
  border: none;
  color: #38bdf8;
  font-size: 11px;
  display: flex;
  align-items: center;
  gap: 4px;
  cursor: pointer;
  padding: 2px 6px;
  border-radius: 4px;
  transition: all 0.15s ease;
}
.btn-rescan-vaults:hover:not(:disabled) {
  background: rgba(56, 189, 248, 0.12);
}
.btn-rescan-vaults:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.spin-icon {
  display: inline-block;
  animation: spin 1s linear infinite;
}

@keyframes spin {
  from { transform: rotate(0deg); }
  to { transform: rotate(360deg); }
}

.vault-count-badge {
  font-size: 11px;
  color: #94a3b8;
  font-weight: normal;
  margin-left: 4px;
}

.discovered-vault-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
  max-height: 165px;
  overflow-y: auto;
  padding-right: 4px;
}

.discovered-vault-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 7px 10px;
  background: rgba(30, 41, 59, 0.45);
  border: 1px solid rgba(51, 65, 85, 0.5);
  border-radius: 8px;
  cursor: pointer;
  transition: all 0.15s ease;
}

.discovered-vault-item:hover {
  background: rgba(56, 189, 248, 0.08);
  border-color: rgba(56, 189, 248, 0.4);
}

.discovered-vault-item.active {
  background: rgba(56, 189, 248, 0.14);
  border-color: #38bdf8;
  box-shadow: 0 0 10px rgba(56, 189, 248, 0.15);
}

.vault-item-left {
  display: flex;
  align-items: center;
  gap: 10px;
  overflow: hidden;
}

.vault-item-icon {
  font-size: 16px;
  flex-shrink: 0;
}

.vault-item-details {
  display: flex;
  flex-direction: column;
  gap: 2px;
  overflow: hidden;
}

.vault-item-name-row {
  display: flex;
  align-items: center;
  gap: 6px;
}

.vault-item-name {
  font-size: 13px;
  font-weight: 600;
  color: #f1f5f9;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.vault-item-badge {
  font-size: 10px;
  background: #38bdf8;
  color: #0f172a;
  font-weight: 700;
  padding: 1px 6px;
  border-radius: 4px;
  white-space: nowrap;
}

.vault-item-meta {
  font-size: 11px;
  color: #94a3b8;
  display: flex;
  align-items: center;
  gap: 4px;
}

.vault-item-size {
  color: #cbd5e1;
}

.vault-item-sep {
  color: #475569;
}

.vault-item-right {
  flex-shrink: 0;
  margin-left: 8px;
}

.vault-item-check {
  font-size: 14px;
  font-weight: bold;
  color: #34d399;
}

.vault-item-switch-btn {
  font-size: 11px;
  color: #38bdf8;
  background: rgba(56, 189, 248, 0.1);
  padding: 2px 8px;
  border-radius: 4px;
  font-weight: 500;
  transition: all 0.15s ease;
}

.discovered-vault-item:hover .vault-item-switch-btn {
  background: #38bdf8;
  color: #0f172a;
}

/* 路径设置区 */
.form-group {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.section-label-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.section-title {
  font-size: 12px;
  font-weight: 600;
  color: var(--text-muted);
}

.section-badge {
  font-size: 11px;
  color: #38bdf8;
  background: rgba(56, 189, 248, 0.12);
  border: 1px solid rgba(56, 189, 248, 0.25);
  padding: 1px 6px;
  border-radius: 4px;
}

.path-action-row {
  display: flex;
  gap: 8px;
  align-items: center;
}

.path-input-wrapper {
  position: relative;
  flex: 1;
  display: flex;
  align-items: center;
}

.input-icon {
  position: absolute;
  left: 10px;
  font-size: 14px;
  pointer-events: none;
}

.vault-path-input {
  width: 100%;
  padding-left: 32px;
  font-size: 13px;
  height: 38px;
}

.readonly-address-bar {
  cursor: pointer !important;
  background: rgba(15, 23, 42, 0.72) !important;
  color: #cbd5e1 !important;
  border: 1px solid rgba(51, 65, 85, 0.6) !important;
  padding-right: 52px !important;
  user-select: all;
  text-overflow: ellipsis;
  transition: all 0.15s ease;
}

.readonly-address-bar:hover {
  border-color: #38bdf8 !important;
  background: rgba(15, 23, 42, 0.88) !important;
}

.readonly-badge {
  position: absolute;
  right: 10px;
  font-size: 10px;
  color: #64748b;
  background: rgba(255, 255, 255, 0.05);
  border: 1px solid rgba(51, 65, 85, 0.5);
  padding: 1px 6px;
  border-radius: 4px;
  pointer-events: none;
  font-weight: 500;
}

.btn-os-dialog {
  display: flex;
  align-items: center;
  gap: 6px;
  background: rgba(56, 189, 248, 0.15);
  border: 1px solid #38bdf8;
  color: #38bdf8;
  padding: 0 14px;
  height: 38px;
  border-radius: 6px;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition: all 0.15s ease;
}
.btn-os-dialog:hover {
  background: rgba(56, 189, 248, 0.25);
  box-shadow: 0 0 10px rgba(56, 189, 248, 0.2);
}

.path-tools-bar {
  display: flex;
  gap: 8px;
}

.tool-btn {
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid rgba(51, 65, 85, 0.6);
  color: #94a3b8;
  padding: 4px 10px;
  border-radius: 5px;
  font-size: 11px;
  cursor: pointer;
  transition: all 0.15s ease;
}
.tool-btn:hover:not(:disabled) {
  background: rgba(255, 255, 255, 0.08);
  color: #f1f5f9;
  border-color: #64748b;
}
.tool-btn:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.vault-metadata-card {
  background: rgba(15, 23, 42, 0.65);
  border: 1px solid rgba(51, 65, 85, 0.7);
  border-radius: 8px;
  padding: 10px 12px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.vault-metadata-card.status-success {
  border-left: 3px solid #34d399;
}
.vault-metadata-card.status-warning {
  border-left: 3px solid #fbbf24;
}
.vault-metadata-card.status-danger {
  border-left: 3px solid #f43f5e;
}
.vault-metadata-card.status-neutral {
  border-left: 3px solid #64748b;
}

.meta-header-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.meta-title-group {
  display: flex;
  align-items: center;
  gap: 6px;
  overflow: hidden;
}

.meta-icon {
  font-size: 14px;
}

.meta-filename {
  font-weight: 600;
  font-size: 13px;
  color: #f1f5f9;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.meta-size-tag {
  font-size: 11px;
  color: #94a3b8;
  background: rgba(255, 255, 255, 0.06);
  padding: 1px 5px;
  border-radius: 3px;
  white-space: nowrap;
}

.meta-state-tag {
  font-size: 11px;
  padding: 2px 8px;
  border-radius: 4px;
  white-space: nowrap;
  font-weight: 600;
}
.meta-state-tag.status-success {
  background: rgba(52, 211, 153, 0.15);
  color: #34d399;
  border: 1px solid rgba(52, 211, 153, 0.3);
}
.meta-state-tag.status-warning {
  background: rgba(251, 191, 36, 0.15);
  color: #fbbf24;
  border: 1px solid rgba(251, 191, 36, 0.3);
}
.meta-state-tag.status-danger {
  background: rgba(244, 63, 94, 0.15);
  color: #f43f5e;
  border: 1px solid rgba(244, 63, 94, 0.3);
}
.meta-state-tag.status-neutral {
  background: rgba(148, 163, 184, 0.1);
  color: #94a3b8;
}

.meta-dir-row {
  font-size: 11px;
  color: #94a3b8;
  display: flex;
  gap: 4px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.meta-dir-label {
  color: #64748b;
  flex-shrink: 0;
}
.meta-dir-text {
  overflow: hidden;
  text-overflow: ellipsis;
  color: #cbd5e1;
}

.meta-hint-row {
  font-size: 11px;
  color: #64748b;
}

.meta-warning-row {
  font-size: 11px;
  color: #fbbf24;
  background: rgba(251, 191, 36, 0.08);
  border: 1px dashed rgba(251, 191, 36, 0.3);
  padding: 4px 8px;
  border-radius: 4px;
  line-height: 1.4;
}

.password-wrapper {
  position: relative;
  display: flex;
  align-items: center;
}

.password-wrapper input {
  width: 100%;
  padding-right: 56px;
}

.toggle-eye {
  position: absolute;
  right: 8px;
  background: transparent;
  color: var(--text-muted);
  font-size: 12px;
  padding: 4px 8px;
  border-radius: 4px;
  border: none;
  cursor: pointer;
}
.toggle-eye:hover {
  color: var(--text-main);
}

.error-box {
  background-color: rgba(239, 68, 68, 0.15);
  border: 1px solid rgba(239, 68, 68, 0.3);
  color: var(--danger);
  padding: 10px 14px;
  border-radius: 8px;
  font-size: 13px;
}

.submit-btn {
  width: 100%;
  padding: 12px;
  font-size: 14px;
  margin-top: 6px;
  cursor: pointer;
  transition: all 0.15s ease;
}
.submit-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.security-notice {
  margin-top: 22px;
  padding-top: 18px;
  border-top: 1px solid var(--border-color);
  font-size: 12px;
  color: var(--text-muted);
  line-height: 1.5;
}

.notice-title {
  font-weight: 600;
  color: var(--text-main);
  margin-bottom: 4px;
}

.oauth-pending-banner {
  background: rgba(137, 180, 250, 0.12);
  border: 1px solid rgba(137, 180, 250, 0.35);
  border-radius: 10px;
  padding: 12px 14px;
  margin-bottom: 18px;
  display: flex;
  align-items: center;
  gap: 12px;
  text-align: left;
}
.pulse-icon {
  font-size: 24px;
}
.banner-title {
  font-size: 13px;
  font-weight: 600;
  color: #89b4fa;
}
.banner-desc {
  font-size: 11px;
  color: #a6adc8;
  margin-top: 2px;
}

.unlock-footer-links {
  margin-top: 16px;
  text-align: center;
}
.btn-text-link {
  background: transparent;
  border: none;
  color: #89b4fa;
  font-size: 12px;
  cursor: pointer;
  padding: 4px 8px;
  border-radius: 4px;
  transition: all 0.2s;
}
.btn-text-link:hover {
  text-decoration: underline;
  background: rgba(137, 180, 250, 0.1);
}

/* 安全警告确认浮窗样式：全局置顶 99999 */
.warning-modal-backdrop {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.82);
  backdrop-filter: blur(8px);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 99999;
  padding: 20px;
}

.warning-modal-card {
  background: #0f172a;
  border: 1px solid rgba(245, 158, 11, 0.55);
  border-radius: 16px;
  width: 100%;
  max-width: 520px;
  box-shadow: 0 25px 50px rgba(0, 0, 0, 0.9), 0 0 30px rgba(245, 158, 11, 0.25);
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.warning-card-header {
  padding: 18px 22px;
  background: rgba(245, 158, 11, 0.1);
  border-bottom: 1px solid rgba(245, 158, 11, 0.25);
  display: flex;
  align-items: center;
  gap: 12px;
}

.warning-badge-icon {
  font-size: 26px;
  flex-shrink: 0;
}

.warning-header-text {
  flex: 1;
}

.warning-header-text h3 {
  font-size: 16px;
  font-weight: 700;
  color: #fbbf24;
  margin: 0 0 2px 0;
}

.warning-header-text p {
  font-size: 11px;
  color: #94a3b8;
  margin: 0;
}

.warning-close-btn {
  background: transparent;
  border: none;
  color: #94a3b8;
  font-size: 22px;
  cursor: pointer;
  padding: 4px;
  line-height: 1;
}
.warning-close-btn:hover {
  color: #f1f5f9;
}

.warning-card-body {
  padding: 20px 22px;
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.critical-warning-box {
  background: rgba(239, 68, 68, 0.12);
  border: 1px solid rgba(239, 68, 68, 0.45);
  border-radius: 10px;
  padding: 14px 16px;
}

.critical-warning-title {
  font-size: 14px;
  font-weight: 700;
  color: #f87171;
  line-height: 1.4;
  margin-bottom: 8px;
}

.critical-warning-desc {
  font-size: 12px;
  color: #fca5a5;
  line-height: 1.5;
  margin: 0;
}

.overwrite-warning-box {
  font-size: 12px;
  color: #fbbf24;
  background: rgba(251, 191, 36, 0.1);
  border: 1px solid rgba(251, 191, 36, 0.4);
  padding: 10px 12px;
  border-radius: 8px;
  line-height: 1.4;
}

.warning-param-list {
  background: rgba(30, 41, 59, 0.45);
  border: 1px solid rgba(51, 65, 85, 0.6);
  border-radius: 8px;
  padding: 12px 14px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.param-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  font-size: 12px;
}

.param-label {
  color: #94a3b8;
  flex-shrink: 0;
}

.param-value {
  color: #f1f5f9;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12px;
}

.param-password-group {
  display: flex;
  align-items: center;
  gap: 8px;
}

.param-password {
  color: #38bdf8;
  font-weight: 600;
  font-size: 13px;
  letter-spacing: 1px;
}

.btn-toggle-modal-pwd {
  background: rgba(255, 255, 255, 0.08);
  border: 1px solid rgba(255, 255, 255, 0.15);
  color: #cbd5e1;
  font-size: 11px;
  padding: 2px 8px;
  border-radius: 4px;
  cursor: pointer;
}
.btn-toggle-modal-pwd:hover {
  background: rgba(255, 255, 255, 0.15);
  color: #fff;
}

.param-tip {
  font-size: 11px;
  color: #fbbf24;
  line-height: 1.4;
  padding-top: 4px;
  border-top: 1px dashed rgba(51, 65, 85, 0.6);
}

.acknowledge-row {
  padding: 4px 0;
}

.checkbox-label {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  cursor: pointer;
  font-size: 12px;
  color: #cbd5e1;
  line-height: 1.4;
}

.checkbox-label input[type="checkbox"] {
  margin-top: 2px;
  cursor: pointer;
  accent-color: #f59e0b;
}

.warning-card-footer {
  padding: 14px 22px 20px 22px;
  border-top: 1px solid rgba(51, 65, 85, 0.6);
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 12px;
  background: rgba(15, 23, 42, 0.4);
}

.btn-danger-confirm {
  background: linear-gradient(135deg, #f59e0b, #d97706);
  color: #0f172a;
  border: none;
  padding: 10px 20px;
  border-radius: 8px;
  font-size: 13px;
  font-weight: 700;
  cursor: pointer;
  transition: all 0.15s ease;
  box-shadow: 0 4px 14px rgba(245, 158, 11, 0.35);
}

.btn-danger-confirm:hover:not(:disabled) {
  background: linear-gradient(135deg, #fbbf24, #f59e0b);
  box-shadow: 0 6px 18px rgba(245, 158, 11, 0.5);
  transform: translateY(-1px);
}

.btn-danger-confirm:disabled {
  opacity: 0.45;
  cursor: not-allowed;
  transform: none;
  box-shadow: none;
}

.warning-modal-fade-enter-active,
.warning-modal-fade-leave-active {
  transition: opacity 0.2s ease;
}

.warning-modal-fade-enter-from,
.warning-modal-fade-leave-to {
  opacity: 0;
}

.mono {
  font-family: ui-monospace, Consolas, Monaco, monospace;
}

.brand-title-wrap {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 10px;
  flex-wrap: wrap;
}

.app-version-pill {
  display: inline-flex;
  align-items: center;
  font-family: ui-monospace, Consolas, Monaco, monospace;
  font-size: 11px;
  font-weight: 700;
  color: #38bdf8;
  background: rgba(56, 189, 248, 0.12);
  border: 1px solid rgba(56, 189, 248, 0.35);
  border-radius: 9999px;
  padding: 2px 8px;
  line-height: 1.3;
  letter-spacing: 0.4px;
  user-select: none;
  cursor: default;
  transition: all 0.2s ease;
}

.app-version-pill:hover {
  background: rgba(56, 189, 248, 0.22);
  border-color: rgba(56, 189, 248, 0.6);
  box-shadow: 0 0 10px rgba(56, 189, 248, 0.3);
}

.footer-version-tag {
  font-family: ui-monospace, Consolas, Monaco, monospace;
  font-size: 11px;
  color: #64748b;
  letter-spacing: 0.5px;
  user-select: none;
  cursor: default;
  transition: color 0.2s ease;
}

.footer-version-tag:hover {
  color: #94a3b8;
}

@media (max-height: 740px) {
  .unlock-container {
    padding: 12px 16px;
  }
  .unlock-card {
    padding: 20px 24px;
  }
  .brand-header {
    margin-bottom: 12px;
  }
  .logo-badge {
    padding: 8px;
    margin-bottom: 6px;
  }
  .brand-header h1 {
    font-size: 18px;
  }
  .discovered-vault-list {
    max-height: 135px;
  }
  .form-body {
    gap: 10px;
  }
}
</style>
