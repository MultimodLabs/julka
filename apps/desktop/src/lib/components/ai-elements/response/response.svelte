<script lang="ts">
  import { Streamdown, type StreamdownProps } from 'streamdown-svelte';
  import githubDarkDefault from '@shikijs/themes/github-dark-default';
  import { cn } from '#lib/utils.js';

  let { content, class: className, ...restProps }: StreamdownProps = $props();

  const compact = {
    code: {
      base: 'relative my-2 flex w-full flex-col gap-0 overflow-hidden rounded-md border border-border bg-sidebar p-0',
      header: 'flex h-7 items-center px-2 text-muted-foreground text-[11px]',
      actions: 'pointer-events-auto absolute top-0.5 right-1 z-10 mt-0 flex h-6 items-center',
      buttons: 'flex shrink-0 items-center gap-1 border-0 bg-transparent p-0',
      container:
        'overflow-x-auto rounded-none border-0 border-t border-border bg-background p-0 text-xs',
      pre: 'm-0 overflow-x-auto rounded-none bg-[var(--sdm-bg,inherit)] px-3 py-2 font-mono dark:bg-[var(--shiki-dark-bg,var(--sdm-bg,inherit))]'
    }
  };
</script>

<div class={cn('w-full [&>*:first-child]:mt-0 [&>*:last-child]:mb-0', className)}>
  <Streamdown
    {content}
    baseTheme="shadcn"
    theme={compact}
    mergeTheme
    lineNumbers={false}
    shikiTheme="github-dark-default"
    shikiThemes={{ 'github-dark-default': githubDarkDefault }}
    {...restProps}
  />
</div>
