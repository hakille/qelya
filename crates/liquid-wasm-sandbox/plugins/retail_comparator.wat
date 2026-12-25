(module
  ;; Host-provided capability gate: returns 1 if host is in manifest.allowed_hosts, else 0.
  (import "env" "check_egress_allowed" (func $check_egress (param i32 i32) (result i32)))

  (memory (export "memory") 1)

  ;; Allowed upstream host
  (data (i32.const 0) "prices.liquid-oracle.net\00")

  ;; Egress denied payload
  (data (i32.const 256)
    "{\"service_id\":\"lsm.global.price_oracle\",\"error\":\"egress_denied\",\"host\":\"prices.liquid-oracle.net\"}\00"
  )

  ;; Unknown action payload
  (data (i32.const 512)
    "{\"service_id\":\"lsm.global.price_oracle\",\"error\":\"unknown_action\"}\00"
  )

  ;; Dynamic JSON template parts for action_id == 1 (compare_price_history)
  (data (i32.const 4096)
    "{\"service_id\":\"lsm.global.price_oracle\",\"action\":\"compare_price_history\",\"product_name\":\"Sony WH-1000XM5\",\"currency\":\"EUR\",\"store_price_minor\":\00"
  )

  (data (i32.const 5120)
    ",\"best_online_minor\":27900,\"savings_minor\":\00"
  )

  (data (i32.const 6144)
    ",\"price_history\":[{\"month\":\"Oct\",\"price_minor\":32900},{\"month\":\"Nov\",\"price_minor\":29900},{\"month\":\"Dec\",\"price_minor\":28900},{\"month\":\"Jan\",\"price_minor\":31500},{\"month\":\"Feb\",\"price_minor\":29400},{\"month\":\"Mar\",\"price_minor\":27900}],\"verified_best_offer\":{\"merchant_id\":\"fnac_direct\",\"merchant_name\":\"Fnac Direct\",\"price_minor\":27900,\"currency\":\"EUR\",\"in_stock\":true,\"delivery_eta\":\"Demain 14h\",\"checkout_endpoint\":\"https://prices.liquid-oracle.net/v1/checkout/fnac-xm5\"},\"single_use_card_ready\":true}\00"
  )

  ;; Scratch buffer for dynamic JSON output starts at 16384 (0x4000).
  ;; Temporary digit stack for u32 formatting starts at 32768 (0x8000).

  (func $cstr_len (param $ptr i32) (result i32)
    (local $len i32)
    (local.set $len (i32.const 0))
    (block $done
      (loop $scan
        (br_if $done (i32.eqz (i32.load8_u (i32.add (local.get $ptr) (local.get $len)))))
        (local.set $len (i32.add (local.get $len) (i32.const 1)))
        (br $scan)
      )
    )
    (local.get $len)
  )

  (func $pack_ptr_len (param $ptr i32) (param $len i32) (result i64)
    (i64.or
      (i64.shl (i64.extend_i32_u (local.get $ptr)) (i64.const 32))
      (i64.extend_i32_u (local.get $len))
    )
  )

  (func $pack_cstr (param $ptr i32) (result i64)
    (call $pack_ptr_len (local.get $ptr) (call $cstr_len (local.get $ptr)))
  )

  ;; Append a NUL-terminated string from $src to $dst, returning new write cursor.
  (func $append_cstr (param $dst i32) (param $src i32) (result i32)
    (local $b i32)
    (block $done
      (loop $copy
        (local.set $b (i32.load8_u (local.get $src)))
        (br_if $done (i32.eqz (local.get $b)))
        (i32.store8 (local.get $dst) (local.get $b))
        (local.set $dst (i32.add (local.get $dst) (i32.const 1)))
        (local.set $src (i32.add (local.get $src) (i32.const 1)))
        (br $copy)
      )
    )
    (local.get $dst)
  )

  ;; Append unsigned decimal representation of $val to $dst, returning new write cursor.
  (func $append_u32 (param $dst i32) (param $val i32) (result i32)
    (local $count i32)
    (local $digit i32)
    (if (i32.eqz (local.get $val))
      (then
        (i32.store8 (local.get $dst) (i32.const 48))
        (return (i32.add (local.get $dst) (i32.const 1)))
      )
    )
    (local.set $count (i32.const 0))
    (block $done_div
      (loop $div_loop
        (br_if $done_div (i32.eqz (local.get $val)))
        (local.set $digit (i32.rem_u (local.get $val) (i32.const 10)))
        (i32.store8
          (i32.add (i32.const 32768) (local.get $count))
          (i32.add (i32.const 48) (local.get $digit))
        )
        (local.set $count (i32.add (local.get $count) (i32.const 1)))
        (local.set $val (i32.div_u (local.get $val) (i32.const 10)))
        (br $div_loop)
      )
    )
    (block $done_emit
      (loop $emit_loop
        (br_if $done_emit (i32.eqz (local.get $count)))
        (local.set $count (i32.sub (local.get $count) (i32.const 1)))
        (i32.store8
          (local.get $dst)
          (i32.load8_u (i32.add (i32.const 32768) (local.get $count)))
        )
        (local.set $dst (i32.add (local.get $dst) (i32.const 1)))
        (br $emit_loop)
      )
    )
    (local.get $dst)
  )

  (func (export "execute_action") (param $action_id i32) (param $param i32) (result i64)
    (local $store_price i32)
    (local $best_online i32)
    (local $savings i32)
    (local $cursor i32)

    ;; Enforce egress capability check before running price comparison
    (if (i32.eqz (call $check_egress (i32.const 0) (call $cstr_len (i32.const 0))))
      (then
        (return (call $pack_cstr (i32.const 256)))
      )
    )

    ;; action_id == 1: compare_price_history(param = store_price_cents)
    (if (i32.eq (local.get $action_id) (i32.const 1))
      (then
        (local.set $best_online (i32.const 27900))
        (if (i32.gt_s (local.get $param) (i32.const 0))
          (then
            (local.set $store_price (local.get $param))
          )
          (else
            (local.set $store_price (i32.const 34900))
          )
        )
        (if (i32.gt_s (local.get $store_price) (local.get $best_online))
          (then
            (local.set $savings (i32.sub (local.get $store_price) (local.get $best_online)))
          )
          (else
            (local.set $savings (i32.const 0))
          )
        )

        ;; Assemble dynamic JSON into buffer starting at 16384
        (local.set $cursor (i32.const 16384))
        (local.set $cursor (call $append_cstr (local.get $cursor) (i32.const 4096)))
        (local.set $cursor (call $append_u32 (local.get $cursor) (local.get $store_price)))
        (local.set $cursor (call $append_cstr (local.get $cursor) (i32.const 5120)))
        (local.set $cursor (call $append_u32 (local.get $cursor) (local.get $savings)))
        (local.set $cursor (call $append_cstr (local.get $cursor) (i32.const 6144)))

        (return
          (call $pack_ptr_len
            (i32.const 16384)
            (i32.sub (local.get $cursor) (i32.const 16384))
          )
        )
      )
    )

    (call $pack_cstr (i32.const 512))
  )
)
