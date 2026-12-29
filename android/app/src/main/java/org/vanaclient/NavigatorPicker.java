package org.vanaclient;

import android.app.Dialog;
import android.os.Build;
import android.graphics.Typeface;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.InsetDrawable;
import android.graphics.drawable.StateListDrawable;
import android.text.Editable;
import android.text.InputFilter;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.BaseAdapter;
import android.widget.EditText;
import android.widget.ImageButton;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/** Destination browser, shared by Classic and Modern. The game owns the area names and ranking. */
final class NavigatorPicker extends Dialog {
    // Same surfaces, type and accent as assets/navigator/panel.lua.
    private static final int INK = 0xff0d1528, FIELD = 0xff1b2e48, AQUA = 0xff8ff3ff;
    private static final int TEXT = 0xffe9f2ff, MUTED = 0xff9fbac9, GOLD = 0xffffcc70;
    private static final int RULE = 0xff2b3d54, PRESSED = 0xff254260, EDGE = 0x8836e2ff;
    private static final String LOCAL = "Nearby", ALL = "All zones";
    private final long id;
    private final int here;
    private final List<String> groups = new ArrayList<>();
    private final java.util.concurrent.ExecutorService nameWorker =
            java.util.concurrent.Executors.newSingleThreadExecutor(r -> new Thread(r, "navigator-names"));
    private volatile int revision;
    private final VanaClientNativeActivity owner;
    private final EditText input;
    private final Map<Integer, Zone> zones = new LinkedHashMap<>();
    private final List<Integer> nearby = new ArrayList<>();
    private final List<String> regions = new ArrayList<>();
    private final List<Zone> results = new ArrayList<>();
    private final Map<String,Integer> counts = new TreeMap<>();
    private String region = LOCAL;
    private int selection = -1;
    private final boolean rename;
    private ListView areas, places;
    private TextView heading, regionHeading, back, reference, wiki;
    private DestinationIndex.Item manual;
    private final DestinationIndex index = new DestinationIndex();
    private final DestinationIndex.Browser browser = new DestinationIndex.Browser(index);
    private final java.util.Set<String> loading = new java.util.HashSet<>();
    private final java.util.Set<String> failed = new java.util.HashSet<>();
    private final Map<String, TextView> tabs = new LinkedHashMap<>();
    private final boolean journalReady;
    private String category = "Zones", entry = "";

    private static native String catalogue(long id, boolean missions);
    private static native String zoneNames(long id, String query, boolean hereOnly);
    private static native int[] matches(long id, String query);
    static native void complete(long id, int zone, String label);

    private static final class Zone {
        final int id, sourceZone;
        final String name, area;
        final DestinationIndex.Item item;
        Zone(DestinationIndex.Item target, boolean steps, boolean single) {
            item = target;
            id = target.id;
            sourceZone = target.zone;
            name = steps ? target.detail : target.title;
            String prefix = target.log.isEmpty() ? "" : target.log + "  ·  ";
            area = steps ? target.area : prefix + (target.key.isEmpty() || single
                    ? target.detail + "  ·  " + target.area
                    : target.available ? "See locations" : target.detail);
        }
        Zone(Zone zone, String name, int choice) {
            id = choice;
            sourceZone = zone.id;
            item = null;
            this.name = name;
            area = zone.name + (choice < -1 ? "  ·  Guide location" : "  ·  Zone only");
        }
        Zone(JSONArray row) throws JSONException {
            item = null;
            id = row.getInt(0);
            sourceZone = id;
            name = row.getString(1);
            area = row.getString(2);
        }
    }

    NavigatorPicker(VanaClientNativeActivity activity, long request, String payload) throws JSONException {
        super(activity, android.R.style.Theme_Material_NoActionBar);
        owner = activity;
        id = request;
        JSONObject data = new JSONObject(payload);
        rename = !data.isNull("label");
        here = data.optInt("here", 0);
        journalReady = data.optBoolean("ready");
        entry = data.isNull("focus") ? "" : data.getString("focus");
        if (!entry.isEmpty()) category = entry.startsWith("m:") ? "Missions" : "Quests";
        fillIndex(index, data.optJSONArray("items"));
        JSONArray rows = data.getJSONArray("zones");
        for (int i = 0; i < rows.length(); i++) {
            Zone zone = new Zone(rows.getJSONArray(i));
            zones.put(zone.id, zone);
            counts.put(zone.area, counts.getOrDefault(zone.area, 0) + 1);
        }
        JSONArray neighbours = data.getJSONArray("near");
        for (int i = 0; i < neighbours.length(); i++) {
            int zone = neighbours.getInt(i);
            if (zones.containsKey(zone) && !nearby.contains(zone)) nearby.add(zone);
        }
        if (!nearby.isEmpty()) regions.add(LOCAL);
        else region = ALL;
        regions.add(ALL);
        regions.addAll(counts.keySet());
        counts.put(LOCAL, nearby.size());
        counts.put(ALL, zones.size());

        LinearLayout page = strip(LinearLayout.VERTICAL);
        page.setPadding(dp(22), dp(10), dp(22), dp(8));
        page.setBackgroundColor(INK);
        View accent = new View(owner);
        accent.setBackground(new GradientDrawable(GradientDrawable.Orientation.LEFT_RIGHT,
                new int[]{0xff36e2ff, 0xff477fff, 0xffa36cff, 0xffff68bf}));
        page.addView(accent, row(2));
        LinearLayout top = strip(LinearLayout.HORIZONTAL);
        if (rename) {
            top.addView(text(data.optBoolean("saving") ? "Save location" : "Rename pin", 20, TEXT, true), flex());
        } else {
            for (String name : new String[]{"Zones","NPCs","Missions","Quests","Players"}) {
                TextView tab = text(name, 15, TEXT, true);
                tab.setGravity(Gravity.CENTER);
                tab.setSingleLine();
                tab.setAutoSizeTextTypeUniformWithConfiguration(12, 15, 1, android.util.TypedValue.COMPLEX_UNIT_SP);
                // The highlight stays compact without shrinking the touch target.
                tab.setBackground(new InsetDrawable(feedback(false), dp(2), dp(7), dp(2), dp(7)));
                tab.setOnClickListener(v -> browse(name, ""));
                tabs.put(name, tab);
                top.addView(tab, flex());
            }
        }
        back = action("Back to map", false);
        back.setOnClickListener(v -> goBack());
        top.addView(back);
        page.addView(top, row(48));

        LinearLayout bar = strip(LinearLayout.HORIZONTAL);
        bar.setBackground(fill(FIELD, RULE));
        input = new EditText(activity);
        input.setBackground(null);
        input.setSingleLine(true);
        input.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        input.setImeOptions(EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_FLAG_NO_FULLSCREEN |
                (rename ? EditorInfo.IME_ACTION_DONE : EditorInfo.IME_ACTION_SEARCH));
        input.setHint(rename ? "Pin name" : "Type or say a zone name");
        input.setHintTextColor(MUTED);
        input.setTextColor(TEXT);
        input.setTextSize(17);
        input.setPadding(dp(15),0,dp(8),0);
        input.setFilters(new InputFilter[]{new InputFilter.LengthFilter(rename ? 40 : 80)});
        if (rename) {
            input.setText(data.getString("label"));
            input.selectAll();
        }
        bar.addView(input, flex());
        ImageButton mic = new ImageButton(activity);
        mic.setContentDescription(rename ? "Dictate pin name" : "Speak destination");
        mic.setImageResource(android.R.drawable.ic_btn_speak_now);
        mic.setColorFilter(AQUA);
        mic.setBackground(feedback(false));
        mic.setOnClickListener(v -> owner.speakDestination(this));
        if (!rename) {
            TextView clear = action("Clear", false);
            clear.setOnClickListener(v -> input.setText(""));
            bar.addView(clear);
        }
        bar.addView(mic, new LinearLayout.LayoutParams(dp(48), dp(48)));
        page.addView(bar, row(48));

        if (!rename) {
            reference = text("", 14, GOLD, false);
            reference.setPadding(dp(10),dp(4),dp(10),dp(4));
            reference.setMaxLines(2);
            reference.setEllipsize(android.text.TextUtils.TruncateAt.END);
            reference.setOnClickListener(v -> {
                if (manual != null) new android.app.AlertDialog.Builder(owner)
                        .setTitle(manual.title).setMessage(manual.detail + "\n\n" + manual.area)
                        .setPositiveButton("Close", null).show();
            });
            page.addView(reference, new LinearLayout.LayoutParams(-1, -2));
            if (index.needsSearch(category, entry)) {
                manual = index.results(category, entry, "").get(0);
                category = "NPCs";
                entry = "";
            }
        }

        if (rename) {
            TextView save = action(data.optBoolean("saving") ? "Save pin" : "Save name", true);
            save.setOnClickListener(v -> saveName());
            LinearLayout.LayoutParams button = row(48);
            button.topMargin = dp(14);
            page.addView(save, button);
        } else {
            LinearLayout heads = strip(LinearLayout.HORIZONTAL);
            regionHeading = text("Regions", 14, MUTED, true);
            regionHeading.setPadding(dp(12), 0, 0, 0);
            heads.addView(regionHeading, weighted(0.36f));
            heading = text("", 14, AQUA, true);
            heading.setPadding(dp(12), 0, 0, 0);
            heading.setMaxLines(2);
            heading.setEllipsize(android.text.TextUtils.TruncateAt.END);
            heads.addView(heading, weighted(0.64f));
            wiki = action("BG Wiki ↗", false);
            wiki.setContentDescription("Open this walkthrough in your browser");
            heads.addView(wiki);
            page.addView(heads, new LinearLayout.LayoutParams(-1, -2));
            heads.setMinimumHeight(dp(36));
            LinearLayout body = strip(LinearLayout.HORIZONTAL);
            body.setGravity(Gravity.TOP);
            areas = list(true);
            places = list(false);
            body.addView(areas, weighted(0.36f));
            body.addView(places, weighted(0.64f));
            page.addView(body, new LinearLayout.LayoutParams(-1, 0, 1f));
            areas.setOnItemClickListener((parent,v,pos,key) -> {
                String group = groups.get(pos);
                if (category.equals("Zones")) {
                    region = group;
                    if (input.length() != 0) input.setText("");
                    else refresh();
                } else {
                    browser.choose(category, group);
                    failed.remove(category);
                    refresh();
                }
                hideKeyboard();
            });
            places.setOnItemClickListener((parent,v,pos,key) -> {
                Zone row = results.get(pos);
                if (row.item != null) {
                    if (!row.item.available) {
                        if (!row.item.key.isEmpty()) {
                            manual = row.item;
                            browse("NPCs", "");
                        }
                        return;
                    }
                    if (entry.isEmpty() && !row.item.key.isEmpty()) {
                        if (current().onlyStop(category, row.item.key) == -1) {
                            browse(category, row.item.key);
                            return;
                        }
                    }
                }
                selection = row.id;
                dismiss();
            });
            input.addTextChangedListener(new TextWatcher() {
                public void beforeTextChanged(CharSequence s,int st,int count,int after) {}
                public void onTextChanged(CharSequence s,int st,int before,int count) {}
                public void afterTextChanged(Editable s) { refresh(); }
            });
            refresh();
        }
        input.setOnEditorActionListener((v,action,event) -> {
            if (rename) saveName(); else hideKeyboard();
            return true;
        });
        top.setFocusableInTouchMode(true);
        top.requestFocus();
        setContentView(page);
        setOnDismissListener(dialog -> {
            input.removeCallbacks(retryNames);
            revision++;
            nameWorker.shutdownNow();
            complete(id,selection,selection==0 ? input.getText().toString().trim() : "");
            owner.pickerClosed(this);
        });
        Window window = getWindow();
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false);
            page.setOnApplyWindowInsetsListener((view, bars) -> {
                android.graphics.Insets safe = bars.getInsets(WindowInsets.Type.systemBars()
                        | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                boolean typing = bars.isVisible(WindowInsets.Type.ime());
                top.setVisibility(typing ? View.GONE : View.VISIBLE);
                view.setPadding(safe.left + dp(22), safe.top + dp(4), safe.right + dp(22), safe.bottom + dp(6));
                return bars;
            });
        }
        window.setStatusBarColor(INK);
        window.setNavigationBarColor(INK);
        window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE |
                WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_HIDDEN);
    }

    private static void fillIndex(DestinationIndex index, JSONArray items) throws JSONException {
        for (int i = 0; items != null && i < items.length(); i++) {
            JSONObject item = items.getJSONObject(i);
            index.add(item.getString("kind"), item.getString("key"), item.getString("title"),
                    item.getString("detail"), item.getString("area"), item.getBoolean("available"),
                    item.isNull("page") ? "" : item.getString("page"),
                    item.optInt("zone", 0), item.optInt("distance", -1));
        }
    }

    private boolean isJournal() {
        return category.equals("Missions") || category.equals("Quests");
    }

    private DestinationIndex current() {
        // Journal shortcuts can directly preview an active step before either book is loaded.
        if (!entry.isEmpty() && !browser.books.containsKey(category)
                && !index.results(category, entry, "").isEmpty()) return index;
        return browser.select(category);
    }

    private void loadBook(String kind) {
        if (failed.contains(kind) || !loading.add(kind)) return;
        new Thread(() -> {
            DestinationIndex loaded = null;
            try {
                String json = catalogue(id, kind.equals("Missions"));
                if (json != null) {
                    JSONObject data = new JSONObject(json);
                    DestinationIndex book = new DestinationIndex(data.getInt("offset"));
                    fillIndex(book, data.getJSONArray("items"));
                    loaded = book;
                }
            } catch (JSONException ignored) {
                // Leave the character's journal available even if the full index fails.
            }
            final DestinationIndex ready = loaded;
            owner.runOnUiThread(() -> {
                if (!isShowing()) return;
                loading.remove(kind);
                if (ready == null) failed.add(kind);
                else browser.books.put(kind, ready);
                if (kind.equals(category) && browser.showAll(kind)) refresh();
            });
        }, "navigator-journal").start();
    }

    void showOrPreview() {
        int only = index.onlyStop(category, entry);
        if (only == -1) {
            show();
            if (current() == null) refresh();
        } else {
            complete(id, only, "");
            owner.pickerClosed(this);
        }
    }

    private void browse(String kind, String key) {
        if (!kind.equals("NPCs") && !kind.equals("Zones")) manual = null;
        if (!category.equals(kind)) areas.setSelection(0);
        category = kind;
        entry = key;
        hideKeyboard();
        if (input.length() == 0) refresh();
        else input.setText("");
    }

    private void goBack() {
        if (entry.isEmpty()) dismiss();
        else browse(category, "");
    }

    @Override public void onBackPressed() { goBack(); }

    private void saveName() {
        if (input.getText().toString().trim().isEmpty()) {
            input.setError("Enter a name");
            return;
        }
        selection = 0;
        dismiss();
    }

    void transcript(String words) {
        if (!isShowing() || words == null || words.trim().isEmpty()) return;
        input.setText(words);
        input.setSelection(input.length());
        hideKeyboard();
    }

    private void hideKeyboard() {
        owner.getSystemService(InputMethodManager.class).hideSoftInputFromWindow(input.getWindowToken(),0);
    }

    private final Runnable retryNames = this::loadNames;

    private void loadNames() {
        if (!isShowing() || !category.equals("NPCs")) return;
        final int version = revision;
        final String q = input.getText().toString().trim();
        final boolean local = browser.scope(category).equals("This zone");
        nameWorker.execute(() -> {
            if (version != revision) return;
            String json = zoneNames(id, q, local);
            if (json == null || version != revision) return;
            if (json.isEmpty()) {
                owner.runOnUiThread(() -> {
                    if (isShowing() && version == revision) input.postDelayed(this.retryNames, 300);
                });
                return;
            }
            List<Zone> extra = new ArrayList<>();
            try {
                JSONArray rows = new JSONArray(json);
                for (int i = 0; i < rows.length(); i++) {
                    JSONArray row = rows.getJSONArray(i);
                    Zone zone = zones.get(row.getInt(0));
                    if (zone == null || local && zone.id != here) continue;
                    extra.add(new Zone(zone, row.getString(1), row.optInt(2, zone.id)));
                }
            } catch (JSONException ignored) {
                return;
            }
            owner.runOnUiThread(() -> {
                if (!isShowing() || version != revision) return;
                java.util.Set<String> seen = new java.util.HashSet<>();
                for (Zone existing : results) {
                    if (existing.item != null) seen.add(existing.item.zone + ":" + existing.name.toLowerCase(java.util.Locale.ROOT));
                }
                for (Zone row : extra) {
                    if (seen.isEmpty() || !seen.contains(row.sourceZone + ":" + row.name.toLowerCase(java.util.Locale.ROOT)))
                        results.add(row);
                }
                heading.setText(results.isEmpty() ? "No matches. Try a shorter name." : npcHeading() + "   ·   " + results.size());
                ((BaseAdapter) places.getAdapter()).notifyDataSetChanged();
            });
        });
    }

    private String npcHeading() {
        String scope = browser.scope(category);
        if (scope.equals(LOCAL)) return "Nearby NPCs";
        if (scope.equals("This zone") && zones.containsKey(here)) return zones.get(here).name + "  ·  NPCs and zone records";
        return "All zones  ·  Type 3+ letters for more names";
    }

    private void refresh() {
        revision++;
        input.removeCallbacks(retryNames);
        String q = input.getText().toString().trim();
        results.clear();
        boolean zonesOnly = category.equals("Zones");
        reference.setVisibility(manual == null ? View.GONE : View.VISIBLE);
        if (manual != null) reference.setText(manual.title + "  ·  " + manual.detail
                + "\nTap for journal details  ·  " + manual.area.replace('\n', ' '));
        groups.clear();
        if (entry.isEmpty()) groups.addAll(zonesOnly ? regions : browser.groups(category));
        areas.setVisibility(groups.isEmpty() ? View.GONE : View.VISIBLE);
        regionHeading.setVisibility(groups.isEmpty() ? View.GONE : View.VISIBLE);
        regionHeading.setText(zonesOnly ? "Regions" : isJournal() ? "Journals" : "Range");
        for (Map.Entry<String, TextView> tab : tabs.entrySet()) {
            boolean active = tab.getKey().equals(category);
            tab.getValue().setTextColor(active ? AQUA : MUTED);
            tab.getValue().setSelected(active);
        }
        back.setText(entry.isEmpty() ? "Back to map" : "Back to " + category);
        input.setHint(entry.isEmpty() ? "Type or say a name" : "Find a stop, NPC or zone");
        DestinationIndex selected = current();
        if (selected == null) {
            if (isShowing()) loadBook(category);
        } else if (!zonesOnly) {
            boolean steps = !entry.isEmpty();
            List<DestinationIndex.Item> matches = steps ? selected.results(category, entry, q)
                    : browser.rows(category, entry, q, here);
            for (DestinationIndex.Item item : matches) {
                boolean single = !steps && selected.onlyStop(category, item.key) != -1;
                results.add(new Zone(item, steps, single));
            }
            if (category.equals("NPCs") && !browser.scope(category).equals(LOCAL))
                input.postDelayed(retryNames, q.isEmpty() ? 0 : 100);
        } else if (!q.isEmpty()) {
            int[] ranked = matches(id,q);
            if (ranked != null) for (int key : ranked) {
                Zone z = zones.get(key);
                if (z != null) results.add(z);
            }
        } else {
            for (Zone zone : zones.values()) {
                if (region.equals(ALL) || region.equals(zone.area) || region.equals(LOCAL) && nearby.contains(zone.id)) {
                    results.add(zone);
                }
            }
        }
        if (zonesOnly && q.isEmpty()) results.sort((a,b) -> a.name.compareToIgnoreCase(b.name));
        String empty = "No matches. Try a shorter name.";
        if (q.isEmpty()) {
            if (!entry.isEmpty()) empty = "This journal entry is no longer active.";
            else if (category.equals("Players")) empty = "No other visible players nearby.";
            else if (browser.showAll(category)) empty = "No entries in this journal.";
            else if (isJournal())
                empty = journalReady ? "No current entries. Select All to browse." : "Open your in-game journal to load progress.";
        }
        if (selected == null) empty = failed.contains(category)
                ? "Journal unavailable. Choose Current or tap a group to retry."
                : "Loading all " + category + "…";
        String section = zonesOnly ? (q.isEmpty() ? region : "Best matches") :
                (category.equals("NPCs") ? npcHeading() : browser.scope(category));
        if (!entry.isEmpty() && !results.isEmpty()) {
            DestinationIndex.Item first = results.get(0).item;
            section = first.title + (first.available ? "  ·  Choose a location" : "  ·  Tap for details");
        }
        DestinationIndex.Item guide = manual;
        if (!entry.isEmpty() && !results.isEmpty()) guide = results.get(0).item;
        String page = guide == null ? "" : guide.page;
        wiki.setVisibility(page.isEmpty() ? View.GONE : View.VISIBLE);
        if (!page.isEmpty()) wiki.setOnClickListener(v -> {
            android.net.Uri link = android.net.Uri.parse("https://www.bg-wiki.com/ffxi/" + page);
            try {
                owner.startActivity(new android.content.Intent(android.content.Intent.ACTION_VIEW, link));
            } catch (android.content.ActivityNotFoundException noBrowser) {
                android.widget.Toast.makeText(owner, "No web browser available.", android.widget.Toast.LENGTH_SHORT).show();
            }
        });
        heading.setText(results.isEmpty() ? empty : section + "   ·   " + results.size());
        ((BaseAdapter) areas.getAdapter()).notifyDataSetChanged();
        ((BaseAdapter) places.getAdapter()).notifyDataSetChanged();
        if (!results.isEmpty()) places.setSelection(0);
    }

    private ListView list(boolean left) {
        ListView list = new ListView(owner);
        list.setSelector(new ColorDrawable(0));
        list.setDivider(new ColorDrawable(RULE));
        list.setDividerHeight(dp(1));
        list.setCacheColorHint(0);
        list.setAdapter(new BaseAdapter() {
            @Override public boolean areAllItemsEnabled() { return left; }
            @Override public boolean isEnabled(int i) {
                return left || results.get(i).item == null || results.get(i).item.available
                        || !results.get(i).item.key.isEmpty();
            }
            public int getCount() { return left ? groups.size() : results.size(); }
            public Object getItem(int i) { return left ? groups.get(i) : results.get(i); }
            public long getItemId(int i) { return i; }
            public View getView(int i, View recycled, ViewGroup group) {
                boolean chosen = left && (category.equals("Zones")
                        ? input.length() == 0 && groups.get(i).equals(region)
                        : groups.get(i).equals(browser.scope(category)));
                LinearLayout line = strip(LinearLayout.HORIZONTAL);
                line.setBackground(feedback(false));
                line.setActivated(chosen);
                line.setPadding(dp(12),dp(4),dp(12),dp(4));
                line.setMinimumHeight(dp(left ? 48 : 52));
                if (left) {
                    String area = groups.get(i);
                    line.addView(text(area,15,chosen ? AQUA : TEXT,chosen), weighted(1));
                    if (category.equals("Zones")) line.addView(text(String.valueOf(counts.get(area)),13,MUTED,false));
                } else {
                    Zone z = results.get(i);
                    LinearLayout label = strip(LinearLayout.VERTICAL);
                    label.addView(text(z.name,17,isEnabled(i) ? TEXT : MUTED,true));
                    label.addView(text(z.area,13,MUTED,false));
                    line.addView(label, weighted(1));
                    if (isEnabled(i)) line.addView(text("›",25,AQUA,true));
                }
                return line;
            }
        });
        return list;
    }

    private int dp(int n) { return Math.round(n * owner.getResources().getDisplayMetrics().density); }
    private GradientDrawable fill(int colour, int edge) {
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(colour);
        if (edge != 0) bg.setStroke(dp(1), edge);
        bg.setCornerRadius(dp(10));
        return bg;
    }
    private StateListDrawable feedback(boolean primary) {
        StateListDrawable states = new StateListDrawable();
        int down = primary ? 0xff66d9ef : PRESSED;
        states.addState(new int[]{android.R.attr.state_pressed}, fill(down, AQUA));
        states.addState(new int[]{android.R.attr.state_focused}, fill(down, AQUA));
        states.addState(new int[]{android.R.attr.state_selected}, fill(FIELD, EDGE));
        states.addState(new int[]{android.R.attr.state_activated}, fill(FIELD, EDGE));
        states.addState(new int[0], fill(primary ? AQUA : 0, 0));
        return states;
    }
    private LinearLayout strip(int orientation) {
        LinearLayout v = new LinearLayout(owner);
        v.setOrientation(orientation);
        v.setGravity(Gravity.CENTER_VERTICAL);
        return v;
    }
    private TextView text(String label,int size,int colour,boolean bold) {
        TextView v = new TextView(owner);
        v.setText(label);
        v.setTextColor(colour);
        v.setTextSize(size);
        v.setIncludeFontPadding(false);
        if (bold) v.setTypeface(Typeface.create("sans-serif-medium",Typeface.NORMAL));
        return v;
    }
    private TextView action(String title,boolean primary) {
        TextView v = text(title,15,primary ? INK : AQUA,true);
        v.setGravity(Gravity.CENTER);
        v.setBackground(feedback(primary));
        v.setPadding(dp(12),0,dp(12),0);
        v.setMinimumHeight(dp(48));
        return v;
    }
    private static LinearLayout.LayoutParams weighted(float weight) {return new LinearLayout.LayoutParams(0,-2,weight);}
    private static LinearLayout.LayoutParams flex() {return new LinearLayout.LayoutParams(0,-1,1);}
    private LinearLayout.LayoutParams row(int height) {return new LinearLayout.LayoutParams(-1,dp(height));}
}
