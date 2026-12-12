# EMD: Todo App

**USRs:** Alex (Owner)
**SVCs:** Todos

**COMs:**
- COM Add Todo
  - properties: todoId, title
  - from: SCR Todo Board
  - to: EVT Todo Added
- COM Complete Todo
  - properties: todoId
  - from: SCR Todo Board
  - to: EVT Todo Completed
- COM Reopen Todo
  - properties: todoId
  - from: SCR Todo Board
  - to: EVT Todo Reopened
- COM Delete Todo
  - properties: todoId
  - from: SCR Todo Board
  - to: EVT Todo Deleted

**EVTs:**
- EVT Todo Added (Todos)
  - properties: todoId, title
  - from: COM Add Todo
  - to: RMO Open Todos
- EVT Todo Completed (Todos)
  - properties: todoId
  - from: COM Complete Todo
  - to: RMO Done Todos, RMO Open Todos
- EVT Todo Reopened (Todos)
  - properties: todoId
  - from: COM Reopen Todo
  - to: RMO Open Todos, RMO Done Todos
- EVT Todo Deleted (Todos)
  - properties: todoId
  - from: COM Delete Todo
  - to: RMO Open Todos

**RMOs:**
- RMO Open Todos (Todos)
  - properties: todoId, title
  - from: EVT Todo Added, EVT Todo Completed, EVT Todo Reopened, EVT Todo Deleted (by todoId)
  - to: SCR Todo Board
- RMO Done Todos (Todos)
  - properties: todoId, title
  - from: EVT Todo Added, EVT Todo Completed, EVT Todo Reopened (by todoId)
  - to: SCR Todo Board

**WFLs:**
- WFL1 Add a todo: SLC1.1–SLC1.2, ends SCR Todo Board
- WFL2 Finish a todo: SLC2.1–SLC2.2, ends SCR Todo Board
- WFL3 Reopen a todo: SLC3.1–SLC3.2, ends SCR Todo Board
- WFL4 Delete a todo: SLC4.1–SLC4.2, ends SCR Todo Board

**MAPs:** (none)

**ERRs:** (none)

**Diagram:**

|  | SLC1.1 | SLC1.2 | SLC2.1 | SLC2.2 | SLC3.1 | SLC3.2 | SLC4.1 | SLC4.2 |
|---|---|---|---|---|---|---|---|---|
| **WFL** | WFL1 Add a todo | WFL1 | WFL2 Finish a todo | WFL2 | WFL3 Reopen a todo | WFL3 | WFL4 Delete a todo | WFL4 |
| **UBA: Alex (Owner)** | SCR Todo Board | SCR Todo Board | SCR Todo Board | SCR Todo Board | SCR Todo Board | SCR Todo Board | SCR Todo Board | SCR Todo Board |
| **MBA** | COM Add Todo | RMO Open Todos | COM Complete Todo | RMO Done Todos | COM Reopen Todo | RMO Open Todos | COM Delete Todo | RMO Open Todos |
| **LBA: Todos** | EVT Todo Added | | EVT Todo Completed | | EVT Todo Reopened | | EVT Todo Deleted | |
| **GWT** | Add → Todo Added | Open Todos | Complete → Done | Done Todos | Reopen → Open | Open Todos | Delete → Deleted | Open Todos |

**Slice types:**
- COM slices: SLC1.1, SLC2.1, SLC3.1, SLC4.1
- RMO slices: SLC1.2, SLC2.2, SLC3.2, SLC4.2

**Arrows between SLCs:**
- EVT Todo Added (SLC1.1) → RMO Open Todos (SLC1.2)
- EVT Todo Added (SLC1.1) → RMO Done Todos (SLC2.2)
- EVT Todo Completed (SLC2.1) → RMO Done Todos (SLC2.2)
- EVT Todo Added (SLC1.1) → RMO Open Todos (SLC3.2)
- EVT Todo Completed (SLC2.1) → RMO Open Todos (SLC3.2)
- EVT Todo Reopened (SLC3.1) → RMO Open Todos (SLC3.2)
- EVT Todo Added (SLC1.1) → RMO Open Todos (SLC4.2)
- EVT Todo Reopened (SLC3.1) → RMO Open Todos (SLC4.2)
- EVT Todo Deleted (SLC4.1) → RMO Open Todos (SLC4.2)

**Properties:**

**WFL1 Add a todo (SLC1.1–SLC1.2)**

**SLC1.1 (COM slice)**
- SCR Todo Board (Alex):
  - heading Todo Board
  - area Add (active)
    - text box Task (title) = Buy milk
    - row, right-aligned
      - button Add (pressed) → COM Add Todo
  - area Open (idle, empty)
- COM Add Todo: todoId = T-1, title = Buy milk
  - (todoId generated on submit — new ID)
- EVT Todo Added (Todos): todoId = T-1, title = Buy milk
- GWT timeline (COM Add Todo):
  - COM Add Todo: todoId = T-1, title = Buy milk
  - EVT Todo Added (Todos): todoId = T-1, title = Buy milk

**SLC1.2 (RMO slice)**
- RMO Open Todos (Todos): todoId = T-1, title = Buy milk
- SCR Todo Board (Alex):
  - heading Todo Board
  - area Open (active)
    - label Task (title) = Buy milk
    - row, right-aligned
      - button Complete → COM Complete Todo
- GWT timeline (RMO Open Todos):
  - EVT Todo Added (Todos): todoId = T-1, title = Buy milk
  - RMO Open Todos (Todos): todoId = T-1, title = Buy milk

**WFL2 Finish a todo (SLC2.1–SLC2.2)**

**SLC2.1 (COM slice)**
- SCR Todo Board (Alex):
  - heading Todo Board
  - area Open (active)
    - label Id (todoId) = T-1
    - label Task (title) = Buy milk
    - row, right-aligned
      - button Complete (pressed) → COM Complete Todo
- COM Complete Todo: todoId = T-1
- EVT Todo Completed (Todos): todoId = T-1
- GWT timeline (COM Complete Todo):
  - EVT Todo Added (Todos): todoId = T-1, title = Buy milk
  - COM Complete Todo: todoId = T-1
  - EVT Todo Completed (Todos): todoId = T-1

**SLC2.2 (RMO slice)**
- RMO Done Todos (Todos): todoId = T-1, title = Buy milk
- SCR Todo Board (Alex):
  - heading Todo Board
  - area Done (active)
    - label Task (title) = Buy milk
    - row, right-aligned
      - button Reopen → COM Reopen Todo
- GWT timeline (RMO Done Todos):
  - EVT Todo Added (Todos): todoId = T-1, title = Buy milk
  - EVT Todo Completed (Todos): todoId = T-1
  - RMO Done Todos (Todos): todoId = T-1, title = Buy milk

**WFL3 Reopen a todo (SLC3.1–SLC3.2)**

**SLC3.1 (COM slice)**
- SCR Todo Board (Alex):
  - heading Todo Board
  - area Done (active)
    - label Id (todoId) = T-1
    - label Task (title) = Buy milk
    - row, right-aligned
      - button Reopen (pressed) → COM Reopen Todo
- COM Reopen Todo: todoId = T-1
- EVT Todo Reopened (Todos): todoId = T-1
- GWT timeline (COM Reopen Todo):
  - EVT Todo Completed (Todos): todoId = T-1
  - COM Reopen Todo: todoId = T-1
  - EVT Todo Reopened (Todos): todoId = T-1

**SLC3.2 (RMO slice)**
- RMO Open Todos (Todos): todoId = T-1, title = Buy milk
- SCR Todo Board (Alex):
  - heading Todo Board
  - area Open (active)
    - label Task (title) = Buy milk
    - row, right-aligned
      - button Delete → COM Delete Todo

**WFL4 Delete a todo (SLC4.1–SLC4.2)**

**SLC4.1 (COM slice)**
- SCR Todo Board (Alex):
  - heading Todo Board
  - area Open (active)
    - label Id (todoId) = T-1
    - label Task (title) = Buy milk
    - row, right-aligned
      - button Delete (pressed) → COM Delete Todo
- COM Delete Todo: todoId = T-1
- EVT Todo Deleted (Todos): todoId = T-1
- GWT timeline (COM Delete Todo):
  - EVT Todo Reopened (Todos): todoId = T-1
  - COM Delete Todo: todoId = T-1
  - EVT Todo Deleted (Todos): todoId = T-1

**SLC4.2 (RMO slice)**
- RMO Open Todos (Todos): todoId = (empty)
- SCR Todo Board (Alex):
  - heading Todo Board
  - area Open (idle, empty)
