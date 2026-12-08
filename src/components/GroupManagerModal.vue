<template>
  <div class="modal-overlay" @click.self="$emit('close')">
    <div class="modal-content">
      <div class="modal-header">
        <div class="title-with-badge">
          <h2>🏷️ 自定义分组管理中心</h2>
          <span class="badge-total">{{ groupsWithCounts.length }} 个活跃分组</span>
        </div>
        <button class="close-btn" @click="$emit('close')">×</button>
      </div>

      <div class="modal-body">
        <div class="info-banner">
          💡 <strong>已有数据管理保障：</strong> 在此新建、重命名或解散分组，将通过原子事务直接更新金库底层持久化数据，所有隶属该分组的账号数据将同步平滑迁移，安全无损。
        </div>

        <!-- 快速新建分组栏 -->
        <div class="create-group-bar">
          <input
            v-model="newGroupName"
            type="text"
            placeholder="输入新分组名称（格式统一采用「XXX分组」，如输入 Google 自动设为 Google分组）..."
            class="input-new-group"
            @keyup.enter="handleCreateGroup"
          />
          <button
            type="button"
            class="btn-create-group"
            :disabled="!newGroupName.trim() || saving"
            @click="handleCreateGroup"
          >
            ＋ 新建分组
          </button>
        </div>

        <!-- 分组列表卡片容器 -->
        <div class="groups-table-wrapper">
          <table class="groups-table">
            <thead>
              <tr>
                <th style="width: 220px;">分组名称</th>
                <th style="width: 120px;">包含账号数</th>
                <th>状态与快捷操作</th>
                <th style="width: 140px; text-align: right;">管理动作</th>
              </tr>
            </thead>
            <tbody>
              <!-- 未分组特殊行 -->
              <tr class="row-ungrouped">
                <td>
                  <GroupBadge name="未分组 / 默认" :is-ungrouped="true" size="md" />
                </td>
                <td>
                  <span class="account-count-pill">{{ ungroupedCount }} 个账号</span>
                </td>
                <td>
                  <span class="desc-text">尚未分配明确标签的已有持久化账号</span>
                </td>
                <td class="action-cell">
                  <button
                    type="button"
                    class="btn-action-text"
                    @click="filterAndClose('__UNGROUPED__')"
                  >
                    查看这些账号
                  </button>
                </td>
              </tr>

              <!-- 自定义分组列表 -->
              <tr v-for="g in groupsWithCounts" :key="g.name" class="row-custom-group">
                <td>
                  <!-- 行内重命名编辑态 -->
                  <div v-if="editingGroupName === g.name" class="inline-edit-box">
                    <input
                      v-model="renameTargetName"
                      type="text"
                      class="input-inline-rename"
                      @keyup.enter="handleConfirmRename(g.name)"
                      @keydown.esc.stop.prevent="editingGroupName = null"
                      ref="renameInputRef"
                    />
                    <button
                      type="button"
                      class="btn-confirm-rename"
                      :disabled="saving"
                      @click="handleConfirmRename(g.name)"
                    >
                      ✓
                    </button>
                    <button
                      type="button"
                      class="btn-cancel-rename"
                      @click="editingGroupName = null"
                    >
                      ✕
                    </button>
                  </div>
                  <!-- 常规展示态 -->
                  <div v-else class="group-pill-cell">
                    <GroupBadge :name="g.name" size="md" />
                  </div>
                </td>
                <td>
                  <span class="account-count-pill active">{{ g.count }} 个账号</span>
                </td>
                <td>
                  <div class="quick-view-cell">
                    <button
                      type="button"
                      class="btn-action-text"
                      @click="filterAndClose(g.name)"
                      title="在主窗口筛选并查看该组账号"
                    >
                      🔍 筛选该组
                    </button>
                  </div>
                </td>
                <td class="action-cell">
                  <div class="btn-group-ops">
                    <button
                      type="button"
                      class="btn-op-icon"
                      title="重命名该分组（组内账号将自动平移至新组名）"
                      @click="handleStartRename(g.name)"
                    >
                      ✏️ 改名
                    </button>
                    <button
                      type="button"
                      class="btn-op-icon danger"
                      title="解散该分组（账号保留并转为未分组状态）"
                      @click="handleDeleteGroup(g.name, g.count)"
                    >
                      🗑️ 解散
                    </button>
                  </div>
                </td>
              </tr>

              <tr v-if="groupsWithCounts.length === 0">
                <td colspan="4" class="empty-cell">
                  暂无自定义分组，您可以在上方输入名称并点击「新建分组」或在表格中直接为账号添加分组
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>

      <div class="modal-footer">
        <span class="footer-hint">支持对现有金库数据随时自由调整、解散或合并</span>
        <button type="button" class="btn-secondary" @click="$emit('close')">完成 / 关闭</button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, nextTick, onMounted } from 'vue';
import type { AccountEntity } from '../types';
import { api } from '../api';
import GroupBadge from './GroupBadge.vue';
import { normalizeGroupName } from '../utils/group-helper';

const props = defineProps<{
  accounts: AccountEntity[];
}>();

const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'refresh'): void;
  (e: 'filter', groupName: string): void;
  (e: 'group-renamed', oldName: string, newName: string): void;
  (e: 'toast', msg: string): void;
}>();

const newGroupName = ref('');
const saving = ref(false);
const editingGroupName = ref<string | null>(null);
const renameTargetName = ref('');
const renameInputRef = ref<HTMLInputElement[] | HTMLInputElement | null>(null);
const persistentGroups = ref<string[]>([]);

async function loadPersistentGroups() {
  try {
    const list = await api.listGroups();
    persistentGroups.value = list;
  } catch (e) {
    console.warn('获取持久化分组列表失败', e);
  }
}

onMounted(() => {
  loadPersistentGroups();
});

// 统计各分组及未分组数据（显式创建的组即使为0个账号也会可靠呈现）
const groupsWithCounts = computed(() => {
  const allSet = new Set<string>(persistentGroups.value);
  for (const acc of props.accounts) {
    const g = (acc.group && acc.group.trim()) || '';
    if (g) allSet.add(g);
  }

  const counts: Record<string, number> = {};
  for (const name of allSet) {
    counts[name] = 0;
  }
  for (const acc of props.accounts) {
    const g = (acc.group && acc.group.trim()) || '';
    if (g && counts[g] !== undefined) {
      counts[g] += 1;
    }
  }

  return Array.from(allSet).map((name) => ({
    name,
    count: counts[name] || 0,
  }));
});

const ungroupedCount = computed(() => {
  return props.accounts.filter((a) => !a.group || !a.group.trim()).length;
});

function filterAndClose(groupName: string) {
  emit('filter', groupName);
  emit('close');
}

async function handleCreateGroup() {
  const name = normalizeGroupName(newGroupName.value);
  if (!name) return;

  if (groupsWithCounts.value.some((g) => g.name.toLowerCase() === name.toLowerCase())) {
    emit('toast', `⚠️ 分组「${name}」已存在`);
    return;
  }

  saving.value = true;
  try {
    const updated = await api.createGroup(name);
    persistentGroups.value = updated;
    newGroupName.value = '';
    emit('toast', `🎉 成功创建并持久化分组「${name}」！`);
    emit('refresh');
  } catch (err: unknown) {
    emit('toast', `❌ 创建分组失败: ${err instanceof Error ? err.message : String(err)}`);
  } finally {
    saving.value = false;
  }
}

function handleStartRename(name: string) {
  editingGroupName.value = name;
  renameTargetName.value = name;
  nextTick(() => {
    const el = Array.isArray(renameInputRef.value)
      ? renameInputRef.value[0]
      : renameInputRef.value;
    el?.focus();
    el?.select();
  });
}

async function handleConfirmRename(oldName: string) {
  const newName = normalizeGroupName(renameTargetName.value);
  if (!newName || newName === oldName) {
    editingGroupName.value = null;
    return;
  }

  saving.value = true;
  try {
    const updatedCount = await api.renameAccountGroup(oldName, newName);
    await loadPersistentGroups();
    const msg =
      `🎉 成功将分组「${oldName}」重命名为「${newName}」，` +
      `已同步更新 ${updatedCount} 个账号！`;
    emit('toast', msg);
    editingGroupName.value = null;
    emit('group-renamed', oldName, newName);
    emit('refresh');
  } catch (err: unknown) {
    emit('toast', `❌ 重命名失败: ${err instanceof Error ? err.message : String(err)}`);
  } finally {
    saving.value = false;
  }
}

async function handleDeleteGroup(groupName: string, count: number) {
  if (!confirm(`确定要解散分组「${groupName}」吗？\n\n该操作会将组内的 ${count} 个账号变更为「未分组」状态，不会删除账号本身。`)) {
    return;
  }

  saving.value = true;
  try {
    const updatedCount = await api.deleteAccountGroup(groupName);
    await loadPersistentGroups();
    emit('toast', `🗑️ 已解散分组「${groupName}」，共 ${updatedCount} 个账号已转为未分组状态`);
    emit('refresh');
  } catch (err: unknown) {
    emit('toast', `❌ 解散分组失败: ${err instanceof Error ? err.message : String(err)}`);
  } finally {
    saving.value = false;
  }
}
</script>

<style scoped>
.modal-overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.7);
  backdrop-filter: blur(4px);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 1050;
  padding: 16px;
}

.modal-content {
  background: var(--bg-card, #1e293b);
  border: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  border-radius: 12px;
  width: 100%;
  max-width: 680px;
  max-height: 85vh;
  display: flex;
  flex-direction: column;
  box-shadow: 0 20px 40px rgba(0, 0, 0, 0.6);
}

.modal-header {
  padding: 14px 20px;
  border-bottom: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.title-with-badge {
  display: flex;
  align-items: center;
  gap: 10px;
}

.modal-header h2 {
  font-size: 1.15rem;
  font-weight: 700;
  color: #f8fafc;
  margin: 0;
}

.badge-total {
  font-size: 0.75rem;
  padding: 2px 8px;
  border-radius: 999px;
  background: rgba(56, 189, 248, 0.15);
  color: #38bdf8;
  font-weight: 600;
}

.close-btn {
  background: none;
  border: none;
  color: #94a3b8;
  font-size: 1.4rem;
  cursor: pointer;
  padding: 2px 8px;
  border-radius: 6px;
}
.close-btn:hover {
  background: rgba(255, 255, 255, 0.08);
  color: #fff;
}

.modal-body {
  padding: 18px 20px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.info-banner {
  background: rgba(14, 165, 233, 0.08);
  border: 1px solid rgba(14, 165, 233, 0.25);
  border-radius: 8px;
  padding: 10px 14px;
  font-size: 0.8rem;
  color: #bae6fd;
  line-height: 1.5;
}

.create-group-bar {
  display: flex;
  gap: 10px;
}

.input-new-group {
  flex: 1;
  background: #0f172a;
  border: 1px solid var(--border-color, #334155);
  border-radius: 8px;
  padding: 8px 12px;
  color: #f1f5f9;
  font-size: 0.85rem;
}
.input-new-group:focus {
  border-color: #38bdf8;
  outline: none;
  box-shadow: 0 0 0 2px rgba(56, 189, 248, 0.2);
}

.btn-create-group {
  background: #0284c7;
  color: #fff;
  border: none;
  border-radius: 8px;
  padding: 8px 16px;
  font-size: 0.85rem;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
}
.btn-create-group:hover:not(:disabled) {
  background: #0369a1;
}
.btn-create-group:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.groups-table-wrapper {
  border: 1px solid var(--border-color, #334155);
  border-radius: 8px;
  overflow: hidden;
  background: #0f172a;
}

.groups-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 0.85rem;
}

.groups-table th {
  background: rgba(30, 41, 59, 0.8);
  padding: 10px 14px;
  text-align: left;
  font-weight: 600;
  color: #94a3b8;
  border-bottom: 1px solid var(--border-color, #334155);
}

.groups-table td {
  padding: 10px 14px;
  border-bottom: 1px solid rgba(51, 65, 85, 0.5);
  color: #cbd5e1;
}

.row-ungrouped td {
  background: rgba(255, 255, 255, 0.02);
}

.account-count-pill {
  font-size: 0.78rem;
  color: #94a3b8;
  background: rgba(0, 0, 0, 0.3);
  padding: 2px 6px;
  border-radius: 4px;
}
.account-count-pill.active {
  color: #a7f3d0;
  background: rgba(16, 185, 129, 0.12);
}

.desc-text {
  font-size: 0.78rem;
  color: #64748b;
}

.btn-action-text {
  background: none;
  border: none;
  color: #38bdf8;
  font-size: 0.78rem;
  cursor: pointer;
  padding: 2px 6px;
  border-radius: 4px;
}
.btn-action-text:hover {
  background: rgba(56, 189, 248, 0.1);
}

.btn-group-ops {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}

.btn-op-icon {
  background: rgba(255, 255, 255, 0.05);
  border: 1px solid var(--border-color, #334155);
  color: #cbd5e1;
  font-size: 0.75rem;
  padding: 3px 8px;
  border-radius: 4px;
  cursor: pointer;
}
.btn-op-icon:hover {
  background: rgba(255, 255, 255, 0.1);
  color: #fff;
}
.btn-op-icon.danger:hover {
  background: rgba(244, 63, 94, 0.15);
  border-color: #f43f5e;
  color: #fb7185;
}

.inline-edit-box {
  display: flex;
  align-items: center;
  gap: 4px;
}

.input-inline-rename {
  background: #0f172a;
  border: 1px solid #38bdf8;
  border-radius: 4px;
  color: #fff;
  padding: 3px 6px;
  font-size: 0.8rem;
  width: 130px;
}

.btn-confirm-rename, .btn-cancel-rename {
  border: none;
  border-radius: 4px;
  padding: 3px 6px;
  font-size: 0.75rem;
  cursor: pointer;
}
.btn-confirm-rename {
  background: #059669;
  color: #fff;
}
.btn-cancel-rename {
  background: rgba(255, 255, 255, 0.1);
  color: #cbd5e1;
}

.empty-cell {
  text-align: center;
  color: #64748b;
  padding: 20px;
  font-size: 0.82rem;
}

.modal-footer {
  padding: 12px 20px;
  border-top: 1px solid var(--border-color, #334155);
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.footer-hint {
  font-size: 0.75rem;
  color: #64748b;
}

.btn-secondary {
  background: rgba(255, 255, 255, 0.08);
  color: #cbd5e1;
  border: 1px solid var(--border-color, #334155);
  padding: 6px 16px;
  border-radius: 6px;
  font-size: 0.85rem;
  cursor: pointer;
}
.btn-secondary:hover {
  background: rgba(255, 255, 255, 0.15);
  color: #fff;
}
</style>

