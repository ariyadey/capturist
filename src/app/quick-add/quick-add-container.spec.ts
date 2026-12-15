import { ComponentFixture, TestBed } from "@angular/core/testing";
import { MatDialog, MatDialogRef, MatDialogState } from "@angular/material/dialog";
import { IpcEvent } from "@cpt/shared/ipc/ipc-event";
import { WindowLabel } from "@cpt/shared/ipc/window-label";
import { EventCallback } from "@tauri-apps/api/event";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { EMPTY } from "rxjs";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { QuickAddContainer } from "./quick-add-container";

describe("QuickAddContainer", () => {
  let component: QuickAddContainer;
  let fixture: ComponentFixture<QuickAddContainer>;
  let listeners: Map<string, EventCallback<unknown>>;
  let unlistenSpies: Array<ReturnType<typeof vi.fn>>;
  let closeSpy: ReturnType<typeof vi.fn>;
  let isDialogOpen: boolean;

  beforeEach(async () => {
    listeners = new Map();
    unlistenSpies = [];
    closeSpy = vi.fn(() => {
      isDialogOpen = false;
    });
    isDialogOpen = false;

    vi.spyOn(WebviewWindow.prototype, "listen").mockImplementation(
      async (event: string, handler: EventCallback<unknown>) => {
        listeners.set(event, handler);
        const unlisten = vi.fn();
        unlistenSpies.push(unlisten);
        return unlisten;
      },
    );

    await TestBed.configureTestingModule({
      imports: [QuickAddContainer],
      providers: [
        {
          provide: MatDialog,
          useValue: {
            open: vi.fn().mockImplementation(() => {
              isDialogOpen = true;
              return { afterClosed: () => EMPTY };
            }),
            getDialogById: vi.fn().mockImplementation((id: string) =>
              id === WindowLabel.QUICK_ADD && isDialogOpen
                ? ({
                    close: closeSpy,
                    getState: () => MatDialogState.OPEN,
                  } as unknown as MatDialogRef<unknown>)
                : undefined,
            ),
          },
        },
      ],
    }).compileComponents();

    fixture = TestBed.createComponent(QuickAddContainer);
    component = fixture.componentInstance;
    fixture.detectChanges();
    await fixture.whenStable();
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("should create", () => {
    expect(component).toBeTruthy();
  });

  it("listens for window deactivation instead of tauri://blur", () => {
    expect(listeners.has(IpcEvent.QUICK_ADD_DEACTIVATED)).toBe(true);
    expect(listeners.has("tauri://blur")).toBe(false);
  });

  it("closes the quick-add dialog when the window is deactivated", () => {
    const handler = listeners.get(IpcEvent.QUICK_ADD_DEACTIVATED);
    expect(handler).toBeDefined();

    handler?.({ event: IpcEvent.QUICK_ADD_DEACTIVATED, id: 1, payload: null });

    expect(closeSpy).toHaveBeenCalledTimes(1);
  });

  it("unregisters all window listeners on destroy", () => {
    fixture.destroy();

    expect(unlistenSpies.length).toBe(2);
    unlistenSpies.forEach((unlisten) => expect(unlisten).toHaveBeenCalledTimes(1));
  });
});
