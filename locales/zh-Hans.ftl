# Tasker — 简体中文
app-title = Tasker

## Views
view-today = 今天
view-upcoming = 即将到来
view-background = 后台
view-onhold = 推迟 / 暂停 / 等待
view-done = 已完成
view-settings = 设置
view-empty = 这里什么都没有。

## Quick add and search
quick-add-hint = 新任务…（!1 高优先级，@明天 18:30 截止时间）
quick-add-error-title = 请先输入标题，再写 !优先级 和 @日期。
quick-add-error-date = 无法识别日期：{ $expr }
search-hint = 搜索标题和描述

## Statuses
status-todo = 待办
status-in_progress = 进行中
status-waiting = 等待中
status-paused = 已暂停
status-postponed = 已推迟
status-done = 已完成
status-cancelled = 已取消

## Priorities
priority-high = 高
priority-medium = 中
priority-low = 低
priority-none = 无优先级

## Task fields
field-title = 标题
field-description = 描述
field-status = 状态
field-priority = 优先级
field-due = 截止时间
field-due-hint = 例如：明天 18:30、31.12 10:00、2小时后
field-repeat = 重复
field-return = 恢复为“待办”的日期
field-created = 创建于
field-updated = 修改于
field-completed = 完成于
field-history = 历史
due-none = 无截止时间
due-clear = 移除截止时间
due-invalid = 无法识别该日期。
due-today = 今天 { $time }
due-tomorrow = 明天 { $time }
due-overdue = 已逾期

## Repeat rules
repeat-none = 不重复
repeat-daily = 每天
repeat-weekdays = 每个工作日
repeat-weekly = 每周
repeat-monthly = 每月（同一天）
repeat-monthly-last = 每月（最后一天）
repeat-yearly = 每年
repeat-interval = 每
repeat-unit = { $unit ->
    [day] 天
    [week] 周
    [month] 个月
   *[year] 年
}
repeat-needs-due = 请先设置截止时间：重复任务必须有截止时间。
repeat-apply = 应用重复规则

## Week days (Monday first)
wd-mo = 一
wd-tu = 二
wd-we = 三
wd-th = 四
wd-fr = 五
wd-sa = 六
wd-su = 日

## Actions
action-save = 保存
action-cancel = 取消
action-delete = 删除
action-delete-confirm = 删除此任务及其历史？
action-done = 完成
action-snooze-15 = +15 分钟
action-snooze-60 = +1 小时
action-snooze-tomorrow = 明天
action-open = 打开
action-dismiss = 忽略
action-set-status = 状态
action-set-priority = 优先级
action-close = 关闭

## Notifications
notify-due = 已到截止时间
notify-pre = { $min } 分钟后到期
notify-repeat = 仍未完成（第 { $n } 次提醒）
notify-returned = 已恢复为“待办”
notify-summary-title = Tasker 未运行期间有 { $n } 个任务逾期
reminder-counter = 第 { $i } / { $n } 个

## Overdue counter (title bar and tray)
overdue-count = { $n } 个逾期

## Tray
tray-show = 显示 Tasker
tray-add = 新任务
tray-quit = 退出

## Settings
settings-language = 语言
settings-language-system = 系统语言
settings-serbian-script = 塞尔维亚语文字
settings-script-latin = 拉丁字母
settings-script-cyrillic = 西里尔字母
settings-first-day = 每周第一天
settings-autostart = 随系统启动（最小化）
settings-autostart-windows = 也可以在 Windows 中关闭：设置 → 应用 → 启动。
settings-autostart-open = 打开
settings-autostart-blocked = 已在 Windows 设置中关闭开机启动。请在 设置 → 应用 → 启动 中打开“Tasks schedule”。
settings-pre-remind = 提前提醒
settings-pre-remind-minutes = 分钟（截止前）
settings-repeat-every = 被忽略的通知每隔
settings-repeat-max = 次（最多）
settings-minutes = 分钟
settings-hotkey = 新建任务的全局快捷键
settings-hotkey-unavailable = 当前会话（Wayland）不支持全局快捷键。请在桌面环境设置中为“tasker --add”命令绑定快捷键。
settings-hotkey-invalid = 无法识别的组合键。示例：ctrl+alt+KeyN
settings-close-exits = 关闭窗口即退出程序
settings-data = 数据
settings-export = 导出为 JSON
settings-import = 从 JSON 导入
settings-import-path = Tasker JSON 导出文件的路径
settings-import-confirm = 导入将替换所有现有任务。导入前会先备份。
settings-backup-now = 立即备份
settings-open-folder = 打开数据文件夹
settings-exported = 已导出到 { $path }
settings-imported = 已导入 { $n } 个任务。
settings-backed-up = 备份已写入 { $path }
settings-error = 错误：{ $msg }

## Database problems
db-broken-title = 无法打开任务数据库
db-broken-text = 文件可能已损坏：{ $msg }
db-restore = 恢复最新的备份（{ $file }）
db-start-empty = 使用空数据库（损坏的文件会保留在旁边）
db-no-backup = 未找到备份。

## History
event-created = 已创建
event-edited = 已编辑
event-status = 状态
event-due = 截止时间
event-priority = 优先级
event-occurrence_done = 本次已完成，下一次

## Settings (2)
settings-week-monday = 星期一
settings-week-sunday = 星期日
settings-no-tray = 此处没有系统托盘：关闭窗口后 Tasker 仍在后台运行；再次启动 Tasker 即可显示窗口。

## Text field menu
edit-cut = 剪切
edit-copy = 复制
edit-paste = 粘贴
edit-select-all = 全选

## Startup errors
error-no-opengl = Tasker 无法打开窗口：显卡驱动不支持 OpenGL 2.0 或更高版本。请更新显卡驱动；在虚拟机或远程桌面中请开启 3D 加速。详细信息：{ $msg }
error-window = Tasker 无法打开窗口。详细信息：{ $msg }

## Quick-add keywords (comma-separated, lower case; "-" = none)
kw-today = 今天
kw-tomorrow = 明天
kw-in = 过
kw-after = 后, 以后
kw-minutes = 分钟, 分
kw-hours = 小时, 个小时
kw-days = 天
